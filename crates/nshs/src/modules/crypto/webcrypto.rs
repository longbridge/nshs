//! What Web Crypto (`crypto.subtle`) needs beyond Node's API: the numbers of
//! a key (a JWK's members, a raw key), and AES-CTR with a counter of any
//! width.

use p256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use rsa::{
    traits::{PrivateKeyParts, PublicKeyParts},
    BigUint, RsaPrivateKey, RsaPublicKey,
};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519Secret};

use crate::{
    modules::crypto::{
        asymmetric::{
            export_private_key, export_public_key, parse_private_key, parse_public_key,
            private_to_public, EcCurve, ParsedPrivateKey, ParsedPublicKey,
        },
        ciphers,
    },
    native::HostError,
};

fn invalid(what: impl std::fmt::Display) -> HostError {
    HostError::type_error(format!("invalid key: {what}"))
}

/// The numbers of a key, each after its length (4 bytes, little-endian).
fn pack(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(parts.iter().map(|p| 4 + p.len()).sum());
    for p in parts {
        out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        out.extend_from_slice(p);
    }
    out
}

fn unpack(mut data: &[u8]) -> Result<Vec<&[u8]>, HostError> {
    let mut out = Vec::new();
    while let Some((len, rest)) = data.split_first_chunk::<4>() {
        let len = u32::from_le_bytes(*len) as usize;
        let part = rest.get(..len).ok_or_else(|| invalid("a cut number"))?;
        out.push(part);
        data = &rest[len..];
    }
    Ok(out)
}

/// The coordinates of an uncompressed point.
fn coordinates(point: &[u8]) -> Vec<Vec<u8>> {
    let half = point.len() / 2;
    vec![point[1..=half].to_vec(), point[half + 1..].to_vec()]
}

fn public_numbers(key: &ParsedPublicKey) -> Vec<Vec<u8>> {
    match key {
        ParsedPublicKey::Rsa(k) => vec![k.n().to_bytes_be(), k.e().to_bytes_be()],
        ParsedPublicKey::P256(k) => coordinates(k.to_encoded_point(false).as_bytes()),
        ParsedPublicKey::P384(k) => coordinates(k.to_encoded_point(false).as_bytes()),
        ParsedPublicKey::P521(k) => coordinates(k.to_encoded_point(false).as_bytes()),
        ParsedPublicKey::Secp256k1(k) => coordinates(k.to_encoded_point(false).as_bytes()),
        ParsedPublicKey::Ed25519(k) => vec![k.as_bytes().to_vec()],
        ParsedPublicKey::X25519(k) => vec![k.as_bytes().to_vec()],
    }
}

/// The numbers of a key in DER: `n e` and, private, `d p q dp dq qi` of an
/// RSA one, `x y` and `d` of an elliptic one, `x` and `d` of an Edwards or
/// Montgomery one.
pub fn numbers(der: &[u8], is_private: bool) -> Result<Vec<u8>, HostError> {
    if !is_private {
        return Ok(pack(&public_numbers(&parse_public_key(der, "der")?)));
    }
    let key = parse_private_key(der, "der")?;
    let mut out = public_numbers(&private_to_public(&key));
    match &key {
        ParsedPrivateKey::Rsa(k) => {
            let mut k = k.clone();
            k.precompute()
                .map_err(|e| invalid(format_args!("RSA: {e}")))?;
            let [p, q] = k.primes() else {
                return Err(invalid("RSA with other than two primes"));
            };
            let missing = || invalid("RSA");
            let qi = k.crt_coefficient().ok_or_else(missing)?;
            out.push(k.d().to_bytes_be());
            out.push(p.to_bytes_be());
            out.push(q.to_bytes_be());
            out.push(k.dp().ok_or_else(missing)?.to_bytes_be());
            out.push(k.dq().ok_or_else(missing)?.to_bytes_be());
            out.push(qi.to_bytes_be());
        }
        ParsedPrivateKey::P256(k) => out.push(k.to_bytes().to_vec()),
        ParsedPrivateKey::P384(k) => out.push(k.to_bytes().to_vec()),
        ParsedPrivateKey::P521(k) => out.push(k.to_bytes().to_vec()),
        ParsedPrivateKey::Secp256k1(k) => out.push(k.to_bytes().to_vec()),
        ParsedPrivateKey::Ed25519(k) => out.push(k.to_bytes().to_vec()),
        ParsedPrivateKey::X25519(k) => out.push(k.to_bytes().to_vec()),
    }
    Ok(pack(&out))
}

fn array32(bytes: &[u8]) -> Result<[u8; 32], HostError> {
    bytes.try_into().map_err(|_| invalid("not of 32 bytes"))
}

/// The key of `kind` (`rsa`, a curve's name, `ed25519`, `x25519`) with
/// [`numbers`] `packed`, in DER (PKCS #8 when it has private ones, else
/// SPKI).
pub fn from_numbers(kind: &str, packed: &[u8]) -> Result<Vec<u8>, HostError> {
    let parts = unpack(packed)?;
    let key = match (kind, &parts[..]) {
        ("rsa", [n, e]) => {
            let (n, e) = (BigUint::from_bytes_be(n), BigUint::from_bytes_be(e));
            let key = RsaPublicKey::new(n, e).map_err(invalid)?;
            return export_public_key(&ParsedPublicKey::Rsa(key), "spki", "der");
        }
        ("rsa", [n, e, d, p, q, ..]) => {
            let [n, e, d, p, q] = [n, e, d, p, q].map(|x| BigUint::from_bytes_be(x));
            let key = RsaPrivateKey::from_components(n, e, d, vec![p, q]).map_err(invalid)?;
            ParsedPrivateKey::Rsa(key)
        }
        ("ed25519" | "x25519", [x]) => {
            let x = array32(x)?;
            let key = if kind == "x25519" {
                ParsedPublicKey::X25519(X25519PublicKey::from(x))
            } else {
                let key = ed25519_dalek::VerifyingKey::from_bytes(&x).map_err(invalid)?;
                ParsedPublicKey::Ed25519(key)
            };
            return export_public_key(&key, "spki", "der");
        }
        ("ed25519" | "x25519", [x, d]) => {
            let (x, d) = (array32(x)?, array32(d)?);
            let key = if kind == "x25519" {
                ParsedPrivateKey::X25519(X25519Secret::from(d))
            } else {
                ParsedPrivateKey::Ed25519(ed25519_dalek::SigningKey::from_bytes(&d))
            };
            if public_numbers(&private_to_public(&key))[0] != x {
                return Err(invalid("its public part is another key's"));
            }
            key
        }
        (_, [x, y]) => {
            let point = [&[4][..], x, y].concat();
            return from_point(kind, &point);
        }
        (_, [x, y, d]) => {
            let key = match EcCurve::parse(kind)? {
                EcCurve::P256 => {
                    ParsedPrivateKey::P256(p256::SecretKey::from_slice(d).map_err(invalid)?)
                }
                EcCurve::P384 => {
                    ParsedPrivateKey::P384(p384::SecretKey::from_slice(d).map_err(invalid)?)
                }
                EcCurve::P521 => {
                    ParsedPrivateKey::P521(p521::SecretKey::from_slice(d).map_err(invalid)?)
                }
                EcCurve::Secp256k1 => {
                    ParsedPrivateKey::Secp256k1(k256::SecretKey::from_slice(d).map_err(invalid)?)
                }
            };
            let public = public_numbers(&private_to_public(&key));
            if public[0] != *x || public[1] != *y {
                return Err(invalid("its public part is another key's"));
            }
            key
        }
        _ => return Err(invalid("numbers missing")),
    };
    export_private_key(&key, "pkcs8", "der")
}

/// The public key of curve `curve` at `point` (SEC 1, compressed or not),
/// in SPKI.
pub fn from_point(curve: &str, point: &[u8]) -> Result<Vec<u8>, HostError> {
    macro_rules! key {
        ($curve:ident, $variant:ident) => {{
            let at = $curve::EncodedPoint::from_bytes(point).map_err(invalid)?;
            let key = Option::from($curve::PublicKey::from_encoded_point(&at));
            ParsedPublicKey::$variant(key.ok_or_else(|| invalid("not on its curve"))?)
        }};
    }
    let key = match EcCurve::parse(curve)? {
        EcCurve::P256 => key!(p256, P256),
        EcCurve::P384 => key!(p384, P384),
        EcCurve::P521 => key!(p521, P521),
        EcCurve::Secp256k1 => key!(k256, Secp256k1),
    };
    export_public_key(&key, "spki", "der")
}

/// A new RSA key with public exponent `e`, in PKCS #8.
pub fn generate_rsa(bits: usize, e: &[u8]) -> Result<Vec<u8>, HostError> {
    let failed = |e| HostError::msg(format!("RSA key generation failed: {e}"));
    let e = BigUint::from_bytes_be(e);
    let key = RsaPrivateKey::new_with_exp(&mut rand_core::OsRng, bits, &e).map_err(failed)?;
    export_private_key(&ParsedPrivateKey::Rsa(key), "pkcs8", "der")
}

/// AES-CTR where the low `width` bits of `counter` count (Web Crypto's
/// `length`), the others staying.
pub fn aes_ctr(key: &[u8], counter: &[u8], width: u32, data: &[u8]) -> Result<Vec<u8>, HostError> {
    let start = <[u8; 16]>::try_from(counter)
        .map(u128::from_be_bytes)
        .map_err(|_| HostError::range_error("AES-CTR: the counter must be 16 bytes"))?;
    let name = format!("aes-{}-ctr", key.len() * 8);
    let run = |at: u128, data: &[u8]| {
        ciphers::cipher_encrypt(&name, key, &at.to_be_bytes(), data, &[], false, 0).map(|r| r.0)
    };
    if width >= 128 {
        return run(start, data);
    }
    let blocks = data.len().div_ceil(16) as u128;
    let mask = (1u128 << width) - 1;
    if blocks > mask + 1 {
        return Err(HostError::range_error("AES-CTR: the counter would repeat"));
    }
    let before = mask + 1 - (start & mask);
    if blocks <= before {
        return run(start, data);
    }
    let (first, second) = data.split_at(before as usize * 16);
    let mut out = run(start, first)?;
    out.extend(run(start & !mask, second)?);
    Ok(out)
}
