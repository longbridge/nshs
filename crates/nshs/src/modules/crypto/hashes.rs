//! RustCrypto-backed hash functions, HMAC, PBKDF2, HKDF, and scrypt.
//!
//! Covers all 52 algorithm names returned by Node.js v22 `crypto.getHashes()`.

use blake2::{Blake2b512, Blake2s256};
use digest::{
    core_api::{BlockSizeUser, CoreWrapper},
    Digest, ExtendableOutput, FixedOutputReset, OutputSizeUser, Update, XofReader,
};
use hmac::{Hmac, Mac, SimpleHmac};
use md5::Md5;
use ripemd::Ripemd160;
use sha1::Sha1;
use sha2::{Sha224, Sha256, Sha384, Sha512, Sha512_224, Sha512_256};
use sha3::{
    CShake128, CShake128Core, CShake256, CShake256Core, Sha3_224, Sha3_256, Sha3_384, Sha3_512,
    Shake128, Shake256, TurboShake128, TurboShake128Core, TurboShake256, TurboShake256Core,
};
use sm3::Sm3;

use crate::native::HostError;

/// Exact list of 52 hash algorithm names returned by Node.js v22
/// `crypto.getHashes()`.
pub const NODE_HASH_NAMES: &[&str] = &[
    "RSA-MD5",
    "RSA-RIPEMD160",
    "RSA-SHA1",
    "RSA-SHA1-2",
    "RSA-SHA224",
    "RSA-SHA256",
    "RSA-SHA3-224",
    "RSA-SHA3-256",
    "RSA-SHA3-384",
    "RSA-SHA3-512",
    "RSA-SHA384",
    "RSA-SHA512",
    "RSA-SHA512/224",
    "RSA-SHA512/256",
    "RSA-SM3",
    "blake2b512",
    "blake2s256",
    "id-rsassa-pkcs1-v1_5-with-sha3-224",
    "id-rsassa-pkcs1-v1_5-with-sha3-256",
    "id-rsassa-pkcs1-v1_5-with-sha3-384",
    "id-rsassa-pkcs1-v1_5-with-sha3-512",
    "md5",
    "md5-sha1",
    "md5WithRSAEncryption",
    "ripemd",
    "ripemd160",
    "ripemd160WithRSA",
    "rmd160",
    "sha1",
    "sha1WithRSAEncryption",
    "sha224",
    "sha224WithRSAEncryption",
    "sha256",
    "sha256WithRSAEncryption",
    "sha3-224",
    "sha3-256",
    "sha3-384",
    "sha3-512",
    "sha384",
    "sha384WithRSAEncryption",
    "sha512",
    "sha512-224",
    "sha512-224WithRSAEncryption",
    "sha512-256",
    "sha512-256WithRSAEncryption",
    "sha512WithRSAEncryption",
    "shake128",
    "shake256",
    "sm3",
    "sm3WithRSAEncryption",
    "ssl3-md5",
    "ssl3-sha1",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlg {
    Md5,
    Md5Sha1,
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
    Sha512_224,
    Sha512_256,
    Sha3_224,
    Sha3_256,
    Sha3_384,
    Sha3_512,
    Shake128,
    Shake256,
    Blake2b512,
    Blake2s256,
    Ripemd160,
    Sm3,
}

impl HashAlg {
    pub fn parse(name: &str) -> Result<Self, HostError> {
        match name.to_ascii_lowercase().as_str() {
            "md5" | "md-5" | "rsa-md5" | "md5withrsaencryption" | "ssl3-md5" => Ok(Self::Md5),
            "md5-sha1" | "md5sha1" => Ok(Self::Md5Sha1),
            "sha1"
            | "sha-1"
            | "rsa-sha1"
            | "rsa-sha1-2"
            | "sha1withrsaencryption"
            | "ssl3-sha1" => Ok(Self::Sha1),
            "sha224" | "sha-224" | "rsa-sha224" | "sha224withrsaencryption" => Ok(Self::Sha224),
            "sha256" | "sha-256" | "rsa-sha256" | "sha256withrsaencryption" => Ok(Self::Sha256),
            "sha384" | "sha-384" | "rsa-sha384" | "sha384withrsaencryption" => Ok(Self::Sha384),
            "sha512" | "sha-512" | "rsa-sha512" | "sha512withrsaencryption" => Ok(Self::Sha512),
            "sha512-224"
            | "sha-512-224"
            | "sha512/224"
            | "rsa-sha512/224"
            | "sha512-224withrsaencryption" => Ok(Self::Sha512_224),
            "sha512-256"
            | "sha-512-256"
            | "sha512/256"
            | "rsa-sha512/256"
            | "sha512-256withrsaencryption" => Ok(Self::Sha512_256),
            "sha3-224" | "rsa-sha3-224" | "id-rsassa-pkcs1-v1_5-with-sha3-224" => {
                Ok(Self::Sha3_224)
            }
            "sha3-256" | "rsa-sha3-256" | "id-rsassa-pkcs1-v1_5-with-sha3-256" => {
                Ok(Self::Sha3_256)
            }
            "sha3-384" | "rsa-sha3-384" | "id-rsassa-pkcs1-v1_5-with-sha3-384" => {
                Ok(Self::Sha3_384)
            }
            "sha3-512" | "rsa-sha3-512" | "id-rsassa-pkcs1-v1_5-with-sha3-512" => {
                Ok(Self::Sha3_512)
            }
            "shake128" | "shake-128" => Ok(Self::Shake128),
            "shake256" | "shake-256" => Ok(Self::Shake256),
            "blake2b512" | "blake2b-512" => Ok(Self::Blake2b512),
            "blake2s256" | "blake2s-256" => Ok(Self::Blake2s256),
            "ripemd160" | "ripemd-160" | "ripemd" | "rmd160" | "rsa-ripemd160"
            | "ripemd160withrsa" => Ok(Self::Ripemd160),
            "sm3" | "rsa-sm3" | "sm3withrsaencryption" => Ok(Self::Sm3),
            _ => Err(HostError::type_error(format!(
                "Digest method not supported: {name}"
            ))),
        }
    }

    pub fn hash(self, data: &[u8], output_length: Option<usize>) -> Result<Vec<u8>, HostError> {
        let out = match self {
            Self::Md5 => Md5::digest(data).to_vec(),
            Self::Md5Sha1 => {
                let mut v = Vec::with_capacity(36);
                v.extend_from_slice(&Md5::digest(data));
                v.extend_from_slice(&Sha1::digest(data));
                v
            }
            Self::Sha1 => Sha1::digest(data).to_vec(),
            Self::Sha224 => Sha224::digest(data).to_vec(),
            Self::Sha256 => Sha256::digest(data).to_vec(),
            Self::Sha384 => Sha384::digest(data).to_vec(),
            Self::Sha512 => Sha512::digest(data).to_vec(),
            Self::Sha512_224 => Sha512_224::digest(data).to_vec(),
            Self::Sha512_256 => Sha512_256::digest(data).to_vec(),
            Self::Sha3_224 => Sha3_224::digest(data).to_vec(),
            Self::Sha3_256 => Sha3_256::digest(data).to_vec(),
            Self::Sha3_384 => Sha3_384::digest(data).to_vec(),
            Self::Sha3_512 => Sha3_512::digest(data).to_vec(),
            Self::Shake128 => {
                let len = output_length.unwrap_or(16);
                let mut h = Shake128::default();
                h.update(data);
                let mut buf = vec![0u8; len];
                h.finalize_xof().read(&mut buf);
                return Ok(buf);
            }
            Self::Shake256 => {
                let len = output_length.unwrap_or(32);
                let mut h = Shake256::default();
                h.update(data);
                let mut buf = vec![0u8; len];
                h.finalize_xof().read(&mut buf);
                return Ok(buf);
            }
            Self::Blake2b512 => Blake2b512::digest(data).to_vec(),
            Self::Blake2s256 => Blake2s256::digest(data).to_vec(),
            Self::Ripemd160 => Ripemd160::digest(data).to_vec(),
            Self::Sm3 => Sm3::digest(data).to_vec(),
        };
        if let Some(len) = output_length {
            if len != out.len() {
                return Err(HostError::range_error(
                    "Output length is only supported for XOF hash functions (shake128, shake256)",
                ));
            }
        }
        Ok(out)
    }
}

/// `bits` bits of the extendable-output function `name` of `data`: cSHAKE
/// with a function's name and a customization, TurboSHAKE with a domain
/// (1 to 127).
pub fn xof(
    name: &str,
    bits: usize,
    function: &[u8],
    customization: &[u8],
    domain: u8,
    data: &[u8],
) -> Result<Vec<u8>, HostError> {
    fn read<X>(mut hash: X, data: &[u8], out: &mut [u8])
    where
        X: Update + ExtendableOutput,
    {
        hash.update(data);
        hash.finalize_xof().read(out);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(bits.div_ceil(8))
        .map_err(|_| HostError::range_error("the output is too long"))?;
    out.resize(bits.div_ceil(8), 0);
    match name {
        "cshake128" => {
            let core = CShake128Core::new_with_function_name(function, customization);
            read::<CShake128>(CoreWrapper::from_core(core), data, &mut out);
        }
        "cshake256" => {
            let core = CShake256Core::new_with_function_name(function, customization);
            read::<CShake256>(CoreWrapper::from_core(core), data, &mut out);
        }
        "turboshake128" => {
            let core = TurboShake128Core::new(domain);
            read::<TurboShake128>(CoreWrapper::from_core(core), data, &mut out);
        }
        "turboshake256" => {
            let core = TurboShake256Core::new(domain);
            read::<TurboShake256>(CoreWrapper::from_core(core), data, &mut out);
        }
        _ => return Err(HostError::type_error(format!("no function {name}"))),
    }
    if let (Some(last), 1..) = (out.last_mut(), bits % 8) {
        *last &= u8::MAX << (8 - bits % 8);
    }
    Ok(out)
}

/// The tables of a CRC of 32 bits, 8 bytes at a time: `POLY` is its
/// polynomial, its bits reversed.
struct Crc<const POLY: u32>;

impl<const POLY: u32> Crc<POLY> {
    const TABLES: [[u32; 256]; 8] = {
        let mut tables = [[0; 256]; 8];
        let mut i = 0;
        while i < 256 {
            let mut crc = i as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ POLY
                } else {
                    crc >> 1
                };
                bit += 1;
            }
            tables[0][i] = crc;
            i += 1;
        }
        let mut t = 1;
        while t < 8 {
            let mut i = 0;
            while i < 256 {
                let before = tables[t - 1][i];
                tables[t][i] = (before >> 8) ^ tables[0][(before & 255) as usize];
                i += 1;
            }
            t += 1;
        }
        tables
    };

    /// The checksum of what `crc` is that of, followed by `data`.
    fn add(crc: u32, data: &[u8]) -> u32 {
        crc_with(crc, data, &Self::TABLES)
    }
}

fn crc_with(crc: u32, data: &[u8], tables: &[[u32; 256]; 8]) -> u32 {
    let mut crc = !crc;
    let (blocks, rest) = data.as_chunks::<8>();
    for block in blocks {
        let word = u64::from_le_bytes(*block) ^ u64::from(crc);
        crc = (0..8).fold(0, |crc, i| {
            crc ^ tables[7 - i][(word >> (8 * i) & 255) as usize]
        });
    }
    for byte in rest {
        crc = (crc >> 8) ^ tables[0][((crc ^ u32::from(*byte)) & 255) as usize];
    }
    !crc
}

/// The CRC-32 (that of zlib) of what `crc` is that of, followed by `data`.
pub fn crc32(crc: u32, data: &[u8]) -> u32 {
    Crc::<0xEDB8_8320>::add(crc, data)
}

/// The same with the polynomial of Castagnoli.
pub fn crc32c(crc: u32, data: &[u8]) -> u32 {
    Crc::<0x82F6_3B78>::add(crc, data)
}

fn hmac_with<D>(key: &[u8], data: &[u8]) -> Result<Vec<u8>, HostError>
where
    D: digest::core_api::CoreProxy,
    D::Core: digest::HashMarker
        + digest::core_api::UpdateCore
        + digest::core_api::FixedOutputCore
        + digest::core_api::BufferKindUser<BufferKind = digest::block_buffer::Eager>
        + Default
        + Clone,
    <D::Core as BlockSizeUser>::BlockSize: digest::typenum::IsLess<digest::typenum::U256>,
    digest::typenum::Le<<D::Core as BlockSizeUser>::BlockSize, digest::typenum::U256>:
        digest::typenum::NonZero,
{
    let mut mac = <Hmac<D> as Mac>::new_from_slice(key)
        .map_err(|e| HostError::msg(format!("HMAC init failed: {e}")))?;
    Mac::update(&mut mac, data);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn simple_hmac_with<D>(key: &[u8], data: &[u8]) -> Result<Vec<u8>, HostError>
where
    D: Digest + BlockSizeUser + Clone,
{
    let mut mac = <SimpleHmac<D> as Mac>::new_from_slice(key)
        .map_err(|e| HostError::msg(format!("HMAC init failed: {e}")))?;
    Mac::update(&mut mac, data);
    Ok(mac.finalize().into_bytes().to_vec())
}

pub fn hmac(alg: HashAlg, key: &[u8], data: &[u8]) -> Result<Vec<u8>, HostError> {
    match alg {
        HashAlg::Md5 => hmac_with::<Md5>(key, data),
        HashAlg::Sha1 => hmac_with::<Sha1>(key, data),
        HashAlg::Sha224 => hmac_with::<Sha224>(key, data),
        HashAlg::Sha256 => hmac_with::<Sha256>(key, data),
        HashAlg::Sha384 => hmac_with::<Sha384>(key, data),
        HashAlg::Sha512 => hmac_with::<Sha512>(key, data),
        HashAlg::Sha512_224 => hmac_with::<Sha512_224>(key, data),
        HashAlg::Sha512_256 => hmac_with::<Sha512_256>(key, data),
        HashAlg::Sha3_224 => hmac_with::<Sha3_224>(key, data),
        HashAlg::Sha3_256 => hmac_with::<Sha3_256>(key, data),
        HashAlg::Sha3_384 => hmac_with::<Sha3_384>(key, data),
        HashAlg::Sha3_512 => hmac_with::<Sha3_512>(key, data),
        HashAlg::Blake2b512 => simple_hmac_with::<Blake2b512>(key, data),
        HashAlg::Blake2s256 => simple_hmac_with::<Blake2s256>(key, data),
        HashAlg::Ripemd160 => hmac_with::<Ripemd160>(key, data),
        HashAlg::Sm3 => hmac_with::<Sm3>(key, data),
        HashAlg::Md5Sha1 | HashAlg::Shake128 | HashAlg::Shake256 => {
            Err(HostError::type_error("HMAC does not support this digest"))
        }
    }
}

fn pbkdf2_with<D>(password: &[u8], salt: &[u8], iterations: u32, keylen: usize) -> Vec<u8>
where
    D: digest::core_api::CoreProxy,
    D::Core: digest::HashMarker
        + digest::core_api::UpdateCore
        + digest::core_api::FixedOutputCore
        + digest::core_api::BufferKindUser<BufferKind = digest::block_buffer::Eager>
        + Default
        + Clone
        + Sync,
    <D::Core as BlockSizeUser>::BlockSize: digest::typenum::IsLess<digest::typenum::U256>,
    digest::typenum::Le<<D::Core as BlockSizeUser>::BlockSize, digest::typenum::U256>:
        digest::typenum::NonZero,
{
    let mut out = vec![0u8; keylen];
    pbkdf2::pbkdf2_hmac::<D>(password, salt, iterations, &mut out);
    out
}

fn pbkdf2_simple_with<D>(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    keylen: usize,
) -> Result<Vec<u8>, HostError>
where
    D: Digest + BlockSizeUser + Clone + Sync,
{
    let mut out = vec![0u8; keylen];
    pbkdf2::pbkdf2::<SimpleHmac<D>>(password, salt, iterations, &mut out)
        .map_err(|e| HostError::msg(format!("PBKDF2 failed: {e}")))?;
    Ok(out)
}

pub fn pbkdf2(
    alg: HashAlg,
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    keylen: usize,
) -> Result<Vec<u8>, HostError> {
    if keylen == 0 {
        return Ok(Vec::new());
    }
    Ok(match alg {
        HashAlg::Md5 => pbkdf2_with::<Md5>(password, salt, iterations, keylen),
        HashAlg::Sha1 => pbkdf2_with::<Sha1>(password, salt, iterations, keylen),
        HashAlg::Sha224 => pbkdf2_with::<Sha224>(password, salt, iterations, keylen),
        HashAlg::Sha256 => pbkdf2_with::<Sha256>(password, salt, iterations, keylen),
        HashAlg::Sha384 => pbkdf2_with::<Sha384>(password, salt, iterations, keylen),
        HashAlg::Sha512 => pbkdf2_with::<Sha512>(password, salt, iterations, keylen),
        HashAlg::Sha512_224 => pbkdf2_with::<Sha512_224>(password, salt, iterations, keylen),
        HashAlg::Sha512_256 => pbkdf2_with::<Sha512_256>(password, salt, iterations, keylen),
        HashAlg::Sha3_224 => pbkdf2_with::<Sha3_224>(password, salt, iterations, keylen),
        HashAlg::Sha3_256 => pbkdf2_with::<Sha3_256>(password, salt, iterations, keylen),
        HashAlg::Sha3_384 => pbkdf2_with::<Sha3_384>(password, salt, iterations, keylen),
        HashAlg::Sha3_512 => pbkdf2_with::<Sha3_512>(password, salt, iterations, keylen),
        HashAlg::Blake2b512 => {
            pbkdf2_simple_with::<Blake2b512>(password, salt, iterations, keylen)?
        }
        HashAlg::Blake2s256 => {
            pbkdf2_simple_with::<Blake2s256>(password, salt, iterations, keylen)?
        }
        HashAlg::Ripemd160 => pbkdf2_with::<Ripemd160>(password, salt, iterations, keylen),
        HashAlg::Sm3 => pbkdf2_with::<Sm3>(password, salt, iterations, keylen),
        HashAlg::Md5Sha1 | HashAlg::Shake128 | HashAlg::Shake256 => {
            return Err(HostError::type_error("PBKDF2 does not support this digest"));
        }
    })
}

fn hkdf_with<D>(ikm: &[u8], salt: &[u8], info: &[u8], keylen: usize) -> Result<Vec<u8>, HostError>
where
    D: OutputSizeUser + FixedOutputReset + Default + Clone + digest::Update,
    D: digest::core_api::CoreProxy,
    D::Core: digest::HashMarker
        + digest::core_api::UpdateCore
        + digest::core_api::FixedOutputCore
        + digest::core_api::BufferKindUser<BufferKind = digest::block_buffer::Eager>
        + Default
        + Clone,
    <D::Core as BlockSizeUser>::BlockSize: digest::typenum::IsLess<digest::typenum::U256>,
    digest::typenum::Le<<D::Core as BlockSizeUser>::BlockSize, digest::typenum::U256>:
        digest::typenum::NonZero,
{
    let salt_opt = if salt.is_empty() { None } else { Some(salt) };
    let hk = hkdf::Hkdf::<D>::new(salt_opt, ikm);
    let mut okm = vec![0u8; keylen];
    hk.expand(info, &mut okm)
        .map_err(|_| HostError::range_error("HKDF keylen exceeds 255 * hash_len"))?;
    Ok(okm)
}

fn hkdf_simple_with<D>(
    ikm: &[u8],
    salt: &[u8],
    info: &[u8],
    keylen: usize,
) -> Result<Vec<u8>, HostError>
where
    D: Digest + BlockSizeUser + FixedOutputReset + Default + Clone,
{
    let salt_opt = if salt.is_empty() { None } else { Some(salt) };
    let hk = hkdf::SimpleHkdf::<D>::new(salt_opt, ikm);
    let mut okm = vec![0u8; keylen];
    hk.expand(info, &mut okm)
        .map_err(|_| HostError::range_error("HKDF keylen exceeds 255 * hash_len"))?;
    Ok(okm)
}

pub fn hkdf(
    alg: HashAlg,
    ikm: &[u8],
    salt: &[u8],
    info: &[u8],
    keylen: usize,
) -> Result<Vec<u8>, HostError> {
    if keylen == 0 {
        return Ok(Vec::new());
    }
    match alg {
        HashAlg::Md5 => hkdf_with::<Md5>(ikm, salt, info, keylen),
        HashAlg::Sha1 => hkdf_with::<Sha1>(ikm, salt, info, keylen),
        HashAlg::Sha224 => hkdf_with::<Sha224>(ikm, salt, info, keylen),
        HashAlg::Sha256 => hkdf_with::<Sha256>(ikm, salt, info, keylen),
        HashAlg::Sha384 => hkdf_with::<Sha384>(ikm, salt, info, keylen),
        HashAlg::Sha512 => hkdf_with::<Sha512>(ikm, salt, info, keylen),
        HashAlg::Sha512_224 => hkdf_with::<Sha512_224>(ikm, salt, info, keylen),
        HashAlg::Sha512_256 => hkdf_with::<Sha512_256>(ikm, salt, info, keylen),
        HashAlg::Sha3_224 => hkdf_with::<Sha3_224>(ikm, salt, info, keylen),
        HashAlg::Sha3_256 => hkdf_with::<Sha3_256>(ikm, salt, info, keylen),
        HashAlg::Sha3_384 => hkdf_with::<Sha3_384>(ikm, salt, info, keylen),
        HashAlg::Sha3_512 => hkdf_with::<Sha3_512>(ikm, salt, info, keylen),
        HashAlg::Blake2b512 => hkdf_simple_with::<Blake2b512>(ikm, salt, info, keylen),
        HashAlg::Blake2s256 => hkdf_simple_with::<Blake2s256>(ikm, salt, info, keylen),
        HashAlg::Ripemd160 => hkdf_with::<Ripemd160>(ikm, salt, info, keylen),
        HashAlg::Sm3 => hkdf_with::<Sm3>(ikm, salt, info, keylen),
        HashAlg::Md5Sha1 | HashAlg::Shake128 | HashAlg::Shake256 => {
            Err(HostError::type_error("HKDF does not support this digest"))
        }
    }
}

pub fn scrypt_derive(
    password: &[u8],
    salt: &[u8],
    keylen: usize,
    n: u64,
    r: u32,
    p: u32,
    maxmem: u64,
) -> Result<Vec<u8>, HostError> {
    if n < 2 || !n.is_power_of_two() {
        return Err(HostError::range_error("scrypt N must be a power of 2 >= 2"));
    }
    if r == 0 || p == 0 {
        return Err(HostError::range_error("scrypt r and p must be > 0"));
    }
    let estimated_mem = 128u64
        .saturating_mul(n)
        .saturating_mul(r as u64)
        .saturating_add(256u64.saturating_mul(r as u64).saturating_mul(p as u64));
    if maxmem > 0 && estimated_mem > maxmem {
        return Err(HostError::range_error("scrypt memory limit exceeded"));
    }
    let log_n = n.trailing_zeros() as u8;
    let params = scrypt::Params::new(log_n, r, p, keylen.max(10))
        .map_err(|e| HostError::range_error(format!("Invalid scrypt params: {e}")))?;
    let mut out = vec![0u8; keylen];
    scrypt::scrypt(password, salt, &params, &mut out)
        .map_err(|e| HostError::msg(format!("scrypt failed: {e}")))?;
    Ok(out)
}

pub fn fill_random(buf: &mut [u8]) -> Result<(), HostError> {
    getrandom::getrandom(buf).map_err(|e| HostError::msg(format!("CSPRNG error: {e}")))
}
