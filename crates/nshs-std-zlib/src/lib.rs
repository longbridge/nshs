//! Standard library `zlib` module for `nshs`, backed by `flate2`, `brotli`,
//! `zstd` and `crc32fast`.

use std::{
    io::Read,
    sync::atomic::{AtomicU64, Ordering},
};

use flate2::{
    read::{DeflateDecoder, DeflateEncoder, GzDecoder, GzEncoder, ZlibDecoder, ZlibEncoder},
    Compression,
};
use nshs_native::{spawn_blocking, ts_module, Extension, HostError, HostModule};

pub const ZLIB_TS: &str = include_str!("../ts/zlib.ts");

/// Builds the `nshs-std-zlib` extension (`zlib`).
pub fn extension() -> Extension {
    Extension::new("nshs-std-zlib")
        .requires_all(["buffer", "stream"])
        .host_module(host_module())
        .ts_module("zlib", ZLIB_TS)
}

nshs_native::define_extension!(extension());

pub fn host_module() -> HostModule {
    host_zlib::module()
}

/// The most bytes one call may decompress to ([`limit_output`]).
static LIMIT: AtomicU64 = AtomicU64::new(u64::MAX);

/// Has every call that decompresses fail once it has made more than `bytes`
/// bytes, in this process, whatever its `maxOutputLength` is: a program can
/// be given a few kilobytes that decompress to gigabytes.
pub fn limit_output(bytes: u64) {
    LIMIT.store(bytes, Ordering::Relaxed);
}

/// What a call does, as `zlib.ts` numbers it.
#[derive(Clone, Copy)]
struct Work {
    op: i32,
    /// The level (or Brotli's quality); below zero the format's own.
    level: i32,
    /// Brotli's window, as a power of two.
    window: i32,
    /// The most bytes it may give; below zero any number.
    limit: f64,
}

impl Work {
    fn run(self, data: &[u8]) -> Result<Vec<u8>, HostError> {
        let level = match self.level {
            ..0 => Compression::default(),
            level => Compression::new(level.min(9) as u32),
        };
        match self.op {
            0 => self.read(data, GzEncoder::new(data, level)),
            1 => self.read(data, ZlibEncoder::new(data, level)),
            2 => self.read(data, DeflateEncoder::new(data, level)),
            3 => {
                let quality = if self.level < 0 {
                    11
                } else {
                    self.level.min(11)
                };
                let window = if self.window < 10 {
                    22
                } else {
                    self.window.min(24)
                };
                let encoder =
                    brotli::CompressorReader::new(data, 8096, quality as u32, window as u32);
                self.read(data, encoder)
            }
            4 => {
                let level = match self.level {
                    ..0 => zstd::DEFAULT_COMPRESSION_LEVEL,
                    level => level,
                };
                let encoder = zstd::stream::read::Encoder::new(data, level);
                self.read(data, encoder.map_err(failed)?)
            }
            5 => self.read(data, GzDecoder::new(data)),
            6 => self.read(data, ZlibDecoder::new(data)),
            7 => self.read(data, DeflateDecoder::new(data)),
            8 => self.read(data, brotli::Decompressor::new(data, 8096)),
            9 => {
                let decoder = zstd::stream::read::Decoder::new(data);
                self.read(data, decoder.map_err(failed)?)
            }
            // Either of the two.
            _ => {
                let gzip = data.starts_with(&[0x1f, 0x8b]);
                let op = if gzip { 5 } else { 6 };
                Work { op, ..self }.run(data)
            }
        }
    }

    /// All that `reader` gives, unless it is too much. One byte past the
    /// limit is enough to know: the rest is not made.
    fn read(self, data: &[u8], reader: impl Read) -> Result<Vec<u8>, HostError> {
        let process = if self.op < 5 {
            u64::MAX
        } else {
            LIMIT.load(Ordering::Relaxed)
        };
        let limit = if self.limit < 0.0 {
            process
        } else {
            process.min(self.limit as u64)
        };
        let cutoff = limit.saturating_add(1);
        let mut out = Vec::with_capacity((data.len() as u64).min(cutoff) as usize);
        reader.take(cutoff).read_to_end(&mut out).map_err(failed)?;
        if out.len() as u64 > limit {
            return Err(HostError::range_error(format!(
                "Cannot create a Buffer larger than {limit} bytes"
            )));
        }
        Ok(out)
    }
}

fn failed(e: std::io::Error) -> HostError {
    HostError::msg(format!("IO Error: {e}"))
}

#[ts_module(name = "native:zlib")]
mod host_zlib {
    use super::*;

    #[ts_fn]
    pub fn run(
        op: i32,
        data: &[u8],
        level: i32,
        window: i32,
        limit: f64,
    ) -> std::result::Result<Vec<u8>, HostError> {
        let work = Work {
            op,
            level,
            window,
            limit,
        };
        work.run(data)
    }

    /// [`run`] on another thread.
    #[ts_fn]
    pub async fn start(
        op: i32,
        data: Vec<u8>,
        level: i32,
        window: i32,
        limit: f64,
    ) -> std::result::Result<Vec<u8>, HostError> {
        let work = Work {
            op,
            level,
            window,
            limit,
        };
        spawn_blocking(move || work.run(&data)).await
    }

    #[ts_fn]
    pub fn crc32(data: &[u8], init: f64) -> f64 {
        let mut h = crc32fast::Hasher::new_with_initial(init as u32);
        h.update(data);
        h.finalize() as f64
    }
}
