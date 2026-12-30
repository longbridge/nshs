//! Built-in core standard library modules for `nshs`
//! (zero Tokio, zero OS/network/filesystem permissions):
//!
//! - `buffer` — `Buffer`, `Blob`, `atob`, `btoa`
//! - `events`
//! - `assert`
//! - `url` — WHATWG `URL` (`url` + `idna`), `URLSearchParams`, `domainToASCII`,
//!   `domainToUnicode`, `fileURLToPath`, `pathToFileURL`
//! - `querystring`
//! - `util` & `util/types` — `format`, `inspect`, `isDeepStrictEqual`,
//!   `TextEncoder`, `TextDecoder` (`encoding_rs`), `parseArgs`, `promisify`,
//!   `callbackify`, `types`
//! - `punycode`
//! - `constants`
//! - `console`
//! - `diagnostics_channel`
//! - `async_hooks` — `AsyncLocalStorage`
//! - `stream`, `stream/promises`, `stream/consumers`, `stream/web`,
//!   `string_decoder`, `readline`, `readline/promises`

use base64::Engine as _;

use crate::vm::{ts_module, HostError, Vm};

const BUFFER_TS: &str = include_str!("../../ts/buffer.ts");
const EVENTS_TS: &str = include_str!("../../ts/events.ts");
const ASSERT_TS: &str = include_str!("../../ts/assert.ts");
const URL_TS: &str = include_str!("../../ts/url.ts");
const QUERYSTRING_TS: &str = include_str!("../../ts/querystring.ts");
const UTIL_TS: &str = include_str!("../../ts/util.ts");
const UTIL_TYPES_TS: &str = include_str!("../../ts/util_types.ts");
const PUNYCODE_TS: &str = include_str!("../../ts/punycode.ts");
const CONSTANTS_TS: &str = include_str!("../../ts/constants.ts");
const CONSOLE_TS: &str = include_str!("../../ts/console.ts");
const DIAGNOSTICS_CHANNEL_TS: &str = include_str!("../../ts/diagnostics_channel.ts");
const ASYNC_HOOKS_TS: &str = include_str!("../../ts/async_hooks.ts");
const STRING_DECODER_TS: &str = include_str!("../../ts/string_decoder.ts");
const STREAM_TS: &str = include_str!("../../ts/stream.ts");
const STREAM_PROMISES_TS: &str = include_str!("../../ts/stream_promises.ts");
const STREAM_CONSUMERS_TS: &str = include_str!("../../ts/stream_consumers.ts");
const STREAM_WEB_TS: &str = include_str!("../../ts/stream_web.ts");
const READLINE_TS: &str = include_str!("../../ts/readline.ts");
const READLINE_PROMISES_TS: &str = include_str!("../../ts/readline_promises.ts");

const CORE_MODULES: &[(&str, &str)] = &[
    ("buffer", BUFFER_TS),
    ("events", EVENTS_TS),
    ("util", UTIL_TS),
    ("util/types", UTIL_TYPES_TS),
    ("assert", ASSERT_TS),
    ("url", URL_TS),
    ("querystring", QUERYSTRING_TS),
    ("punycode", PUNYCODE_TS),
    ("constants", CONSTANTS_TS),
    ("console", CONSOLE_TS),
    ("diagnostics_channel", DIAGNOSTICS_CHANNEL_TS),
    ("async_hooks", ASYNC_HOOKS_TS),
    ("string_decoder", STRING_DECODER_TS),
    ("stream", STREAM_TS),
    ("stream/promises", STREAM_PROMISES_TS),
    ("stream/consumers", STREAM_CONSUMERS_TS),
    ("stream/web", STREAM_WEB_TS),
    ("readline", READLINE_TS),
    ("readline/promises", READLINE_PROMISES_TS),
];

/// The most bytes one buffer may have in a VM without a heap limit.
const MAX_BYTES: usize = 1 << 30;

/// Returns whether `name` is one of the pure-computation standard library
/// modules built directly into `nshs`.
pub(crate) fn is_core_module(name: &str) -> bool {
    CORE_MODULES.iter().any(|(n, _)| *n == name)
}

/// Registers built-in private `native:core` and all pure-computation virtual
/// TypeScript standard library modules on `vm`.
pub(crate) fn register(vm: &mut Vm) {
    let owners = CORE_MODULES.iter().map(|(name, _)| *name);
    let max_bytes = (vm.config.max_heap).map_or(MAX_BYTES, |heap| heap.min(MAX_BYTES)) as f64;
    let host = host_core::module().func("maxBytes", move || max_bytes);
    vm.register_module(host.private_to(owners))
        .expect("register built-in native:core");
    for &(name, src) in CORE_MODULES {
        vm.register_ts_module(name, src)
            .expect("register built-in virtual TS module");
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    Ascii,
    Latin1,
    Windows1252,
    Hex,
    Base64,
    Base64Url,
    Utf16Le,
    Utf16Be,
}

/// The encoding of `label`, as LLRT and the Encoding Standard name them
/// (and Node.js: `binary`, `base64url`).
fn parse_encoding(label: &str) -> std::result::Result<Encoding, HostError> {
    Ok(match label.trim_ascii().to_ascii_lowercase().as_str() {
        "utf8" | "utf-8" | "buffer" | "unicode-1-1-utf-8" | "unicode11utf8" | "unicode20utf8"
        | "x-unicode20utf8" => Encoding::Utf8,
        "ascii" | "us-ascii" | "ansi_x3.4-1968" => Encoding::Ascii,
        "latin1" | "binary" | "cp819" | "csisolatin1" | "ibm819" | "iso-8859-1" | "iso-ir-100"
        | "iso8859-1" | "iso88591" | "iso_8859-1" | "iso_8859-1:1987" | "l1" => Encoding::Latin1,
        "windows-1252" | "cp1252" | "x-cp1252" => Encoding::Windows1252,
        "hex" => Encoding::Hex,
        "base64" => Encoding::Base64,
        "base64url" => Encoding::Base64Url,
        "utf16le" | "utf-16le" | "utf-16" | "ucs2" | "ucs-2" | "csunicode" | "iso-10646-ucs-2"
        | "unicode" | "unicodefeff" => Encoding::Utf16Le,
        "utf16be" | "utf-16be" | "unicodefffe" => Encoding::Utf16Be,
        _ => {
            return Err(HostError::msg(format!(
                "The \"{label}\" encoding is not supported"
            )))
        }
    })
}

/// The characters of Windows-1252's bytes `0x80..=0x9F` (those it has none
/// for stand for themselves).
const WINDOWS_1252: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(s: &str) -> std::result::Result<Vec<u8>, HostError> {
    let (pairs, rest) = s.as_bytes().as_chunks::<2>();
    let decode = |&[hi, lo]: &[u8; 2]| Some((hex_val(hi)? << 4) | hex_val(lo)?);
    let bytes: Option<Vec<u8>> = pairs.iter().map(decode).collect();
    bytes
        .filter(|_| rest.is_empty())
        .ok_or_else(|| HostError::msg("HexError"))
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

/// Base64 as the web decodes it: white space is skipped and the padding may
/// be left out; `None` for anything else.
fn decode_base64(s: &str) -> Option<Vec<u8>> {
    use base64::{
        alphabet::STANDARD,
        engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    };

    const FORGIVING: GeneralPurpose = GeneralPurpose::new(
        &STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(DecodePaddingMode::RequireNone),
    );
    let mut text: Vec<u8> = (s.bytes())
        .filter(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0C'))
        .collect();
    if text.len().is_multiple_of(4) {
        for _ in 0..2 {
            text.pop_if(|b| *b == b'=');
        }
    }
    FORGIVING.decode(&text).ok()
}

/// [`decode_base64`] of base64url too, for `Buffer`.
fn decode_any_base64(s: &str) -> std::result::Result<Vec<u8>, HostError> {
    let standard = if s.contains(['-', '_']) {
        decode_base64(&s.replace('-', "+").replace('_', "/"))
    } else {
        decode_base64(s)
    };
    standard.ok_or_else(|| HostError::msg("Base64Error"))
}

fn percent_decode_bytes(s: &str) -> std::result::Result<Vec<u8>, HostError> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return Err(HostError::msg("URI malformed"));
            }
            let (Some(hi), Some(lo)) = (hex_val(b[i + 1]), hex_val(b[i + 2])) else {
                return Err(HostError::msg("URI malformed"));
            };
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// The text of UTF-16 `bytes`; a byte left over is no character either.
fn utf16_text(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (pairs, rest) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|&pair| unit(pair)).collect();
    let mut text = String::from_utf16_lossy(&units);
    // (After half a pair of surrogates it is part of the same one.)
    let half = units.last().is_some_and(|u| (0xD800..0xDC00).contains(u));
    if !rest.is_empty() && !half {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    text
}

/// `[protocol, username, password, hostname, port, pathname, search, hash,
/// hasAuthority("1"/"0")]` of `url`. (An empty query is `?`, no query is empty;
/// so is the hash.)
fn url_parts(url: &url::Url) -> Vec<String> {
    use url::quirks;

    let has_authority = if url.has_authority() { "1" } else { "0" };
    vec![
        quirks::protocol(url).to_string(),
        quirks::username(url).to_string(),
        quirks::password(url).to_string(),
        quirks::hostname(url).to_string(),
        quirks::port(url).to_string(),
        quirks::pathname(url).to_string(),
        url.query().map(|q| format!("?{q}")).unwrap_or_default(),
        url.fragment().map(|f| format!("#{f}")).unwrap_or_default(),
        has_authority.to_string(),
    ]
}

#[ts_module(name = "native:core")]
mod host_core {
    use super::*;

    #[ts_fn]
    pub fn is_encoding(enc: &str) -> bool {
        parse_encoding(enc).is_ok()
    }

    #[ts_fn]
    pub fn is_utf8(enc: &str) -> bool {
        matches!(parse_encoding(enc), Ok(Encoding::Utf8))
    }

    #[ts_fn]
    pub fn str_to_bytes(s: &str, enc: &str) -> std::result::Result<Vec<u8>, HostError> {
        match parse_encoding(enc)? {
            Encoding::Utf8 => Ok(s.as_bytes().to_vec()),
            Encoding::Ascii | Encoding::Latin1 => {
                Ok(s.encode_utf16().map(|u| (u & 0xFF) as u8).collect())
            }
            Encoding::Windows1252 => {
                let byte = |u: u16| {
                    let high = WINDOWS_1252.iter().position(|&c| c == u);
                    high.map_or(u as u8, |i| 0x80 + i as u8)
                };
                Ok(s.encode_utf16().map(byte).collect())
            }
            Encoding::Utf16Le => Ok(s.encode_utf16().flat_map(u16::to_le_bytes).collect()),
            Encoding::Utf16Be => Ok(s.encode_utf16().flat_map(u16::to_be_bytes).collect()),
            Encoding::Hex => decode_hex(s),
            Encoding::Base64 | Encoding::Base64Url => decode_any_base64(s),
        }
    }

    #[ts_fn]
    pub fn bytes_to_str(bytes: &[u8], enc: &str) -> std::result::Result<String, HostError> {
        match parse_encoding(enc)? {
            Encoding::Utf8 => Ok(String::from_utf8_lossy(bytes).into_owned()),
            Encoding::Ascii => Ok(bytes.iter().map(|&b| (b & 0x7F) as char).collect()),
            Encoding::Latin1 => Ok(bytes.iter().map(|&b| b as char).collect()),
            Encoding::Windows1252 => {
                let char_of = |&b: &u8| {
                    let high = usize::from(b).checked_sub(0x80);
                    let unit = high.and_then(|i| WINDOWS_1252.get(i)).copied();
                    char::from_u32(u32::from(unit.unwrap_or(b.into()))).unwrap_or(char::from(b))
                };
                Ok(bytes.iter().map(char_of).collect())
            }
            Encoding::Utf16Le => Ok(utf16_text(bytes, u16::from_le_bytes)),
            Encoding::Utf16Be => Ok(utf16_text(bytes, u16::from_be_bytes)),
            Encoding::Hex => Ok(encode_hex(bytes)),
            Encoding::Base64 => Ok(base64::engine::general_purpose::STANDARD.encode(bytes)),
            Encoding::Base64Url => {
                Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
            }
        }
    }

    /// The bytes `start..end` of `bytes` (clamped) decoded with `enc`.
    #[ts_fn]
    pub fn bytes_range_to_str(
        bytes: &[u8],
        start: i32,
        end: i32,
        enc: &str,
    ) -> std::result::Result<String, HostError> {
        let end = (end.max(0) as usize).min(bytes.len());
        let start = (start.max(0) as usize).min(end);
        bytes_to_str(&bytes[start..end], enc)
    }

    #[ts_fn]
    pub fn byte_length(s: &str, enc: &str) -> std::result::Result<i32, HostError> {
        Ok(str_to_bytes(s, enc)?.len() as i32)
    }

    /// Multi-encoding TextDecoder backed by `encoding_rs` (supports UTF-8,
    /// UTF-16LE/BE, Latin-1/Windows-1252, GBK/GB18030, Shift_JIS, EUC-JP,
    /// EUC-KR, Big5, ISO-8859-*, etc.).
    #[ts_fn]
    pub fn text_decoder_canonical(label: &str) -> std::result::Result<String, HostError> {
        let trimmed = label.trim();
        let l = if trimmed.is_empty() { "utf-8" } else { trimmed };
        let Some(enc) = encoding_rs::Encoding::for_label(l.as_bytes()) else {
            return Err(HostError::range_error(format!(
                "The \"{label}\" encoding is not supported"
            )));
        };
        Ok(enc.name().to_ascii_lowercase())
    }

    #[ts_fn]
    pub fn text_decode(
        bytes: &[u8],
        label: &str,
        fatal: bool,
        ignore_bom: bool,
    ) -> std::result::Result<String, HostError> {
        let enc = encoding_rs::Encoding::for_label(label.trim().as_bytes())
            .ok_or_else(|| HostError::range_error(format!("Unsupported encoding: {label}")))?;
        let slice = if !ignore_bom {
            if enc == encoding_rs::UTF_8 && bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                &bytes[3..]
            } else if (enc == encoding_rs::UTF_16LE && bytes.starts_with(&[0xFF, 0xFE]))
                || (enc == encoding_rs::UTF_16BE && bytes.starts_with(&[0xFE, 0xFF]))
            {
                &bytes[2..]
            } else {
                bytes
            }
        } else {
            bytes
        };
        let (cow, had_errors) = enc.decode_without_bom_handling(slice);
        if fatal && had_errors {
            return Err(HostError::type_error(
                "The encoded data was not valid for encoding",
            ));
        }
        Ok(cow.into_owned())
    }

    #[ts_fn]
    pub fn f32_to_bytes(v: f64, le: bool) -> Vec<u8> {
        let f = v as f32;
        if le {
            f.to_le_bytes().to_vec()
        } else {
            f.to_be_bytes().to_vec()
        }
    }

    #[ts_fn]
    pub fn bytes_to_f32(b: &[u8], off: i32, le: bool) -> std::result::Result<f64, HostError> {
        let off = usize::try_from(off).map_err(|_| HostError::range_error("Index out of range"))?;
        if off + 4 > b.len() {
            return Err(HostError::range_error("Index out of range"));
        }
        let arr = [b[off], b[off + 1], b[off + 2], b[off + 3]];
        let f = if le {
            f32::from_le_bytes(arr)
        } else {
            f32::from_be_bytes(arr)
        };
        Ok(f as f64)
    }

    #[ts_fn]
    pub fn f64_to_bytes(v: f64, le: bool) -> Vec<u8> {
        if le {
            v.to_le_bytes().to_vec()
        } else {
            v.to_be_bytes().to_vec()
        }
    }

    #[ts_fn]
    pub fn bytes_to_f64(b: &[u8], off: i32, le: bool) -> std::result::Result<f64, HostError> {
        let off = usize::try_from(off).map_err(|_| HostError::range_error("Index out of range"))?;
        if off + 8 > b.len() {
            return Err(HostError::range_error("Index out of range"));
        }
        let arr = [
            b[off],
            b[off + 1],
            b[off + 2],
            b[off + 3],
            b[off + 4],
            b[off + 5],
            b[off + 6],
            b[off + 7],
        ];
        Ok(if le {
            f64::from_le_bytes(arr)
        } else {
            f64::from_be_bytes(arr)
        })
    }

    #[ts_fn]
    pub fn bytes_to_bigint64_str(
        b: &[u8],
        off: i32,
        le: bool,
        signed: bool,
    ) -> std::result::Result<String, HostError> {
        let off = usize::try_from(off).map_err(|_| HostError::range_error("Index out of range"))?;
        if off + 8 > b.len() {
            return Err(HostError::range_error("Index out of range"));
        }
        let arr = [
            b[off],
            b[off + 1],
            b[off + 2],
            b[off + 3],
            b[off + 4],
            b[off + 5],
            b[off + 6],
            b[off + 7],
        ];
        if signed {
            let v = if le {
                i64::from_le_bytes(arr)
            } else {
                i64::from_be_bytes(arr)
            };
            Ok(v.to_string())
        } else {
            let v = if le {
                u64::from_le_bytes(arr)
            } else {
                u64::from_be_bytes(arr)
            };
            Ok(v.to_string())
        }
    }

    #[ts_fn]
    pub fn bigint64_str_to_bytes(
        s: &str,
        le: bool,
        signed: bool,
    ) -> std::result::Result<Vec<u8>, HostError> {
        if signed {
            let v: i64 = s
                .parse()
                .map_err(|_| HostError::range_error("Value out of signed 64-bit integer range"))?;
            Ok(if le {
                v.to_le_bytes().to_vec()
            } else {
                v.to_be_bytes().to_vec()
            })
        } else {
            let v: u64 = s.parse().map_err(|_| {
                HostError::range_error("Value out of unsigned 64-bit integer range")
            })?;
            Ok(if le {
                v.to_le_bytes().to_vec()
            } else {
                v.to_be_bytes().to_vec()
            })
        }
    }

    /// The bytes of base64 `s`, each as a character; `None` if it is not
    /// base64.
    #[ts_fn]
    pub fn atob(s: &str) -> Option<String> {
        Some(decode_base64(s)?.into_iter().map(char::from).collect())
    }

    /// The bytes that are the characters of `s`, in base64; `None` if one
    /// is not a byte.
    #[ts_fn]
    pub fn btoa(s: &str) -> Option<String> {
        let bytes: std::result::Result<Vec<u8>, _> = s.chars().map(u8::try_from).collect();
        Some(base64::engine::general_purpose::STANDARD.encode(bytes.ok()?))
    }

    #[ts_fn]
    pub fn is_windows() -> bool {
        cfg!(windows)
    }

    /// WHATWG URL parser backed by the `url` crate: the parts of a URL
    /// ([`url_parts`]).
    #[ts_fn]
    pub fn parse_url(input: &str, base: &str) -> std::result::Result<Vec<String>, HostError> {
        let parsed = if base.is_empty() {
            url::Url::parse(input)
        } else {
            let base_url = url::Url::parse(base)
                .map_err(|e| HostError::type_error(format!("Invalid base URL '{base}': {e}")))?;
            base_url.join(input)
        }
        .map_err(|_| HostError::type_error(format!("Invalid URL: {input}")))?;
        Ok(url_parts(&parsed))
    }

    /// The parts of `href` ([`url_parts`]) with `value` set as its property
    /// `name`, as the WHATWG setters do: what is not valid changes nothing.
    #[ts_fn]
    pub fn set_url(
        href: &str,
        name: &str,
        value: &str,
    ) -> std::result::Result<Vec<String>, HostError> {
        use url::quirks;

        let mut url = url::Url::parse(href)
            .map_err(|_| HostError::type_error(format!("Invalid URL: {href}")))?;
        let _ = match name {
            "protocol" => quirks::set_protocol(&mut url, value),
            "username" => quirks::set_username(&mut url, value),
            "password" => quirks::set_password(&mut url, value),
            "host" => quirks::set_host(&mut url, value),
            "hostname" => quirks::set_hostname(&mut url, value),
            "port" => quirks::set_port(&mut url, value),
            "pathname" => {
                quirks::set_pathname(&mut url, value);
                Ok(())
            }
            "search" => {
                quirks::set_search(&mut url, value);
                Ok(())
            }
            _ => {
                quirks::set_hash(&mut url, value);
                Ok(())
            }
        };
        Ok(url_parts(&url))
    }

    #[ts_fn]
    pub fn domain_to_ascii(domain: &str) -> String {
        idna::domain_to_ascii(domain).unwrap_or_default()
    }

    #[ts_fn]
    pub fn domain_to_unicode(domain: &str) -> String {
        match idna::domain_to_unicode(domain) {
            (out, Ok(())) => out,
            _ => String::new(),
        }
    }

    #[ts_fn]
    pub fn file_url_to_path(url_str: &str) -> std::result::Result<String, HostError> {
        let rest = url_str
            .strip_prefix("file://")
            .ok_or_else(|| HostError::type_error("The URL must be of scheme file"))?;
        let (host, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };
        // (An encoded separator would give the path another component.)
        let lower = path.to_ascii_lowercase();
        if lower.contains("%2f") || cfg!(windows) && lower.contains("%5c") {
            return Err(HostError::type_error(if cfg!(windows) {
                "File URL path must not include encoded \\ or / characters"
            } else {
                "File URL path must not include encoded / characters"
            }));
        }
        let malformed = |_| HostError::type_error("URI malformed");
        let decoded = String::from_utf8(percent_decode_bytes(path)?).map_err(malformed)?;
        if cfg!(windows) {
            if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
                let unc = decoded.replace('/', "\\");
                return Ok(format!("\\\\{host}{unc}"));
            }
            let p = decoded.strip_prefix('/').unwrap_or(&decoded);
            let bytes = p.as_bytes();
            if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
                return Err(HostError::type_error("File URL path must be absolute"));
            }
            Ok(p.replace('/', "\\"))
        } else {
            if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
                return Err(HostError::type_error(
                    "File URL host must be \"localhost\" or empty on this platform",
                ));
            }
            Ok(decoded)
        }
    }

    #[ts_fn]
    pub fn path_to_file_url(path: &str) -> String {
        let abs = if std::path::Path::new(path).is_absolute() {
            std::path::PathBuf::from(path)
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        };
        let raw = abs.to_string_lossy();
        let normalized = if cfg!(windows) {
            format!("/{}", raw.replace('\\', "/").trim_start_matches('/'))
        } else {
            raw.into_owned()
        };
        let mut out = String::from("file://");
        for b in normalized.bytes() {
            match b {
                b'%' => out.push_str("%25"),
                b' ' => out.push_str("%20"),
                b'#' => out.push_str("%23"),
                b'?' => out.push_str("%3F"),
                b'\\' => out.push_str("%5C"),
                b'\n' => out.push_str("%0A"),
                b'\r' => out.push_str("%0D"),
                b'\t' => out.push_str("%09"),
                b'[' => out.push_str("%5B"),
                b']' => out.push_str("%5D"),
                0x00..=0x1F | 0x7F..=0xFF => {
                    out.push_str(&format!("%{:02X}", b));
                }
                _ => out.push(b as char),
            }
        }
        out
    }

    #[ts_fn]
    pub fn strip_vt(s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == 0x1B && i + 1 < bytes.len() {
                match bytes[i + 1] {
                    b'[' => {
                        i += 2;
                        while i < bytes.len() && !(0x40..=0x7E).contains(&bytes[i]) {
                            i += 1;
                        }
                        if i < bytes.len() {
                            i += 1;
                        }
                        continue;
                    }
                    b']' => {
                        i += 2;
                        while i < bytes.len() {
                            if bytes[i] == 0x07 {
                                i += 1;
                                break;
                            }
                            if bytes[i] == 0x1B && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                                i += 2;
                                break;
                            }
                            i += 1;
                        }
                        continue;
                    }
                    _ => {
                        i += 2;
                        continue;
                    }
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    #[ts_fn]
    pub fn write_stdout(s: &str) {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(s.as_bytes());
        let _ = out.flush();
    }

    #[ts_fn]
    pub fn write_stderr(s: &str) {
        use std::io::Write;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(s.as_bytes());
        let _ = err.flush();
    }
}
