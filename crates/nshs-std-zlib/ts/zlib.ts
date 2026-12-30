/**
 * Compression, decompression, and CRC-32 checksum utilities (`zlib`).
 *
 * Provides synchronous, callback-based asynchronous, and streaming (`Transform`)
 * APIs for Gzip, Deflate, raw Deflate, auto-detect Unzip, Brotli, and Zstandard,
 * along with IEEE 802.3 CRC-32 calculation.
 *
 * @module
 * @example
 * ```ts
 * import * as zlib from "zlib";
 *
 * const compressed = zlib.gzipSync("hello world");
 * const original = zlib.gunzipSync(compressed).toString("utf8");
 * ```
 */

import * as _zlib from "native:zlib";
import { Buffer, _bytesOf } from "buffer";

/** Bytes to work on: a string (as UTF-8), a buffer or a view of one. */
export type InputType = string | ArrayBuffer | ArrayBufferView;
import { Transform } from "stream";

/** Flush mode, compression level, and Brotli parameter constants exposed on {@link constants}. */
export interface ZlibConstants {
  /** Allow deflate to decide how much data to accumulate before producing output (`0`). */
  Z_NO_FLUSH: number;
  /** Flush all pending output without aligning to a byte boundary (`1`). */
  Z_PARTIAL_FLUSH: number;
  /** Flush all pending output aligned to a byte boundary (`2`). */
  Z_SYNC_FLUSH: number;
  /** Flush all output and reset the compression state (`3`). */
  Z_FULL_FLUSH: number;
  /** Finish the compression stream (`4`). */
  Z_FINISH: number;
  /** Compression level `0`: store without compression. */
  Z_NO_COMPRESSION: number;
  /** Compression level `1`: fastest compression. */
  Z_BEST_SPEED: number;
  /** Compression level `9`: maximum compression ratio. */
  Z_BEST_COMPRESSION: number;
  /** Default zlib compression level (`-1`). */
  Z_DEFAULT_COMPRESSION: number;
  /** Brotli operation: process input (`0`). */
  BROTLI_OPERATION_PROCESS: number;
  /** Brotli operation: flush pending output (`1`). */
  BROTLI_OPERATION_FLUSH: number;
  /** Brotli operation: finalize the stream (`2`). */
  BROTLI_OPERATION_FINISH: number;
  /** Brotli parameter key for compression quality (`1`). */
  BROTLI_PARAM_QUALITY: number;
  /** Brotli parameter key for sliding window size (`2`). */
  BROTLI_PARAM_LGWIN: number;
  /** Default Brotli compression quality (`11`). */
  BROTLI_DEFAULT_QUALITY: number;
  /** Default Brotli sliding window size (`22`). */
  BROTLI_DEFAULT_WINDOW: number;
}

/** Compression level, flush mode, and Brotli tuning constants. */
export const constants: ZlibConstants = {
  Z_NO_FLUSH: 0,
  Z_PARTIAL_FLUSH: 1,
  Z_SYNC_FLUSH: 2,
  Z_FULL_FLUSH: 3,
  Z_FINISH: 4,
  Z_NO_COMPRESSION: 0,
  Z_BEST_SPEED: 1,
  Z_BEST_COMPRESSION: 9,
  Z_DEFAULT_COMPRESSION: -1,
  BROTLI_OPERATION_PROCESS: 0,
  BROTLI_OPERATION_FLUSH: 1,
  BROTLI_OPERATION_FINISH: 2,
  BROTLI_PARAM_QUALITY: 1,
  BROTLI_PARAM_LGWIN: 2,
  BROTLI_DEFAULT_QUALITY: 11,
  BROTLI_DEFAULT_WINDOW: 22,
};

/**
 * Configuration options for zlib/gzip/deflate compression functions and streams.
 *
 * Pass `{ level: constants.Z_BEST_SPEED }` (`1`) for minimal CPU usage,
 * `{ level: constants.Z_BEST_COMPRESSION }` (`9`) for smallest output size, or omit
 * `level` (default `-1`) for the library's balanced default.
 *
 * @example
 * ```ts
 * import { gzipSync, constants } from "zlib";
 *
 * const fast = gzipSync("payload", { level: constants.Z_BEST_SPEED });
 * const small = gzipSync("payload", { level: constants.Z_BEST_COMPRESSION });
 * ```
 */
export interface ZlibOptions extends OutputOptions {
  /** Compression level from `0` (none) to `9` (best), or `-1` for default. */
  level?: number;
}

/** Configuration options for Zstandard compression functions. */
export interface ZstdOptions extends OutputOptions {
  /** Compression level from `1` (fastest) to `22` (best); `3` by default. */
  level?: number;
}

/** Options of every function: also of those that decompress. */
export interface OutputOptions {
  /**
   * The most bytes the output may have: when it would have more, a
   * `RangeError` is thrown (or given to the callback).
   */
  maxOutputLength?: number;
}

/**
 * Configuration options for Brotli compression functions and streams.
 *
 * Quality ranges from `0` (fastest) to `11` (maximum compression, slower). Lower values
 * such as `4`–`6` are well suited for dynamic HTTP responses, while `11` is ideal for
 * pre-compressed static assets.
 *
 * @example
 * ```ts
 * import { brotliCompressSync } from "zlib";
 *
 * const br = brotliCompressSync("hello world", { quality: 6, lgwin: 22 });
 * ```
 */
export interface BrotliOptions extends OutputOptions {
  /** Compression quality from `0` (fastest) to `11` (best). */
  quality?: number;
  /** Base-2 logarithm of the LZ77 sliding window size (defaults to `22`). */
  lgwin?: number;
}

/**
 * Node-style error-first callback invoked when an asynchronous zlib operation completes.
 *
 * @param err - Error if compression/decompression failed, or `null` on success.
 * @param result - Resulting `Buffer` (`undefined` when `err` is non-null).
 */
export type ZlibCallback = (err: Error | null, result: Buffer) => void;

// What the host does (`nshs-std-zlib/src/lib.rs`).
const GZIP = 0;
const DEFLATE = 1;
const DEFLATE_RAW = 2;
const BROTLI = 3;
const ZSTD = 4;
const GUNZIP = 5;
const INFLATE = 6;
const INFLATE_RAW = 7;
const UNBROTLI = 8;
const UNZSTD = 9;
const UNZIP = 10;

/** The options of any function. */
interface Options extends ZlibOptions, BrotliOptions {}

/** `options.maxOutputLength` (-1: none). */
function limitOf(options?: OutputOptions): number {
  const limit = options?.maxOutputLength;
  if (limit === undefined) return -1;
  if (typeof limit !== "number") throw new TypeError("options.maxOutputLength must be a number");
  if (!(limit >= 0)) throw new RangeError("options.maxOutputLength must be a non-negative number");
  return limit;
}

function levelOf(options?: Options): number {
  return Math.trunc(options?.level ?? options?.quality ?? -1);
}

function run(op: number, data: InputType, options?: Options): Buffer {
  const limit = limitOf(options);
  return new Buffer(_zlib.run(op, _bytesOf(data), levelOf(options), options?.lgwin ?? 22, limit));
}

/** Does it on another thread, then calls the callback, which is the last of
 * the arguments. */
function start(op: number, data: InputType, options: Options | ZlibCallback, callback?: ZlibCallback): void {
  const done = typeof options === "function" ? options : callback;
  if (typeof done !== "function") throw new TypeError("Callback parameter is not a function");
  const given = typeof options === "function" ? undefined : options;
  const limit = limitOf(given);
  _zlib.start(op, _bytesOf(data), levelOf(given), given?.lgwin ?? 22, limit).then(
    (bytes: u8[]) => done(null, new Buffer(bytes)),
    (e: Error) => done(e, undefined!),
  );
}

/**
 * Synchronously compresses `data` using Gzip (RFC 1952).
 *
 * Strings are encoded as UTF-8 before compression. Defaults to `Z_DEFAULT_COMPRESSION`
 * (`-1`) when `options.level` is omitted.
 *
 * @param data - Input string (UTF-8) or `Buffer` to compress.
 * @param options - Optional compression level settings (`0`–`9` or `-1`).
 * @returns Gzip-compressed `Buffer`.
 * @example
 * ```ts
 * import { gzipSync, gunzipSync } from "zlib";
 *
 * const gz = gzipSync("hello world", { level: 6 });
 * console.log(gunzipSync(gz).toString("utf8")); // "hello world"
 * ```
 */
export function gzipSync(data: InputType, options?: ZlibOptions): Buffer {
  return run(GZIP, data, options);
}

/**
 * Synchronously decompresses a Gzip-compressed `Buffer`.
 *
 * @param data - Gzip-encoded `Buffer`.
 * @returns Decompressed `Buffer`.
 * @throws {Error} If `data` is corrupted, truncated, or not valid Gzip data.
 * @example
 * ```ts
 * import { gzipSync, gunzipSync } from "zlib";
 *
 * const gz = gzipSync("hello world");
 * const text = gunzipSync(gz).toString("utf8");
 * ```
 */
export function gunzipSync(data: InputType, options?: OutputOptions): Buffer {
  return run(GUNZIP, data, options);
}

/**
 * Synchronously compresses `data` using Deflate with a zlib header and Adler-32 trailer (RFC 1950).
 *
 * Strings are encoded as UTF-8 before compression.
 *
 * @param data - Input string (UTF-8) or `Buffer` to compress.
 * @param options - Optional compression level settings (`0`–`9` or `-1` default).
 * @returns Deflate-compressed `Buffer`.
 * @example
 * ```ts
 * import { deflateSync, inflateSync } from "zlib";
 *
 * const compressed = deflateSync("hello deflate", { level: 9 });
 * const restored = inflateSync(compressed).toString("utf8");
 * ```
 */
export function deflateSync(data: InputType, options?: ZlibOptions): Buffer {
  return run(DEFLATE, data, options);
}

/**
 * Synchronously decompresses a zlib-wrapped Deflate `Buffer` (RFC 1950).
 *
 * @param data - Deflate-encoded `Buffer`.
 * @returns Decompressed `Buffer`.
 * @throws {Error} If `data` is corrupted or not valid zlib-wrapped Deflate data.
 * @example
 * ```ts
 * import { deflateSync, inflateSync } from "zlib";
 *
 * const buf = deflateSync("payload");
 * console.log(inflateSync(buf).toString("utf8")); // "payload"
 * ```
 */
export function inflateSync(data: InputType, options?: OutputOptions): Buffer {
  return run(INFLATE, data, options);
}

/**
 * Synchronously compresses `data` using raw Deflate (RFC 1951, without zlib or Gzip framing).
 *
 * Commonly used in ZIP archives and WebSocket per-message-deflate extensions.
 *
 * @param data - Input string (UTF-8) or `Buffer` to compress.
 * @param options - Optional compression level settings (`0`–`9` or `-1` default).
 * @returns Raw Deflate-compressed `Buffer`.
 * @example
 * ```ts
 * import { deflateRawSync, inflateRawSync } from "zlib";
 *
 * const raw = deflateRawSync("raw payload");
 * console.log(inflateRawSync(raw).toString("utf8")); // "raw payload"
 * ```
 */
export function deflateRawSync(data: InputType, options?: ZlibOptions): Buffer {
  return run(DEFLATE_RAW, data, options);
}

/**
 * Synchronously decompresses a raw Deflate `Buffer` (RFC 1951).
 *
 * @param data - Raw Deflate-encoded `Buffer`.
 * @returns Decompressed `Buffer`.
 * @throws {Error} If `data` is not valid raw Deflate data.
 * @example
 * ```ts
 * import { deflateRawSync, inflateRawSync } from "zlib";
 *
 * const raw = deflateRawSync("hello");
 * const out = inflateRawSync(raw).toString("utf8");
 * ```
 */
export function inflateRawSync(data: InputType, options?: OutputOptions): Buffer {
  return run(INFLATE_RAW, data, options);
}

/**
 * Synchronously decompresses either a Gzip or zlib Deflate `Buffer` by auto-detecting the header.
 *
 * Useful when handling HTTP responses or payloads whose framing could be either Gzip or Deflate.
 *
 * @param data - Gzip- or Deflate-encoded `Buffer`.
 * @returns Decompressed `Buffer`.
 * @throws {Error} If `data` is neither valid Gzip nor valid zlib Deflate data.
 * @example
 * ```ts
 * import { gzipSync, deflateSync, unzipSync } from "zlib";
 *
 * const a = unzipSync(gzipSync("one")).toString("utf8");
 * const b = unzipSync(deflateSync("two")).toString("utf8");
 * ```
 */
export function unzipSync(data: InputType, options?: OutputOptions): Buffer {
  return run(UNZIP, data, options);
}

/**
 * Synchronously compresses `data` using Brotli (RFC 7932).
 *
 * Typically achieves better compression ratios than Gzip for text assets. Strings are
 * encoded as UTF-8. Defaults to library quality and `lgwin: 22` when `options` is omitted.
 *
 * @param data - Input string (UTF-8) or `Buffer` to compress.
 * @param options - Optional Brotli `quality` (`0`–`11`) and `lgwin` sliding window settings.
 * @returns Brotli-compressed `Buffer`.
 * @example
 * ```ts
 * import { brotliCompressSync, brotliDecompressSync } from "zlib";
 *
 * const br = brotliCompressSync("hello brotli", { quality: 5 });
 * console.log(brotliDecompressSync(br).toString("utf8")); // "hello brotli"
 * ```
 */
export function brotliCompressSync(data: InputType, options?: BrotliOptions): Buffer {
  return run(BROTLI, data, options);
}

/**
 * Synchronously decompresses a Brotli-compressed `Buffer`.
 *
 * @param data - Brotli-encoded `Buffer`.
 * @returns Decompressed `Buffer`.
 * @throws {Error} If `data` is corrupted or not valid Brotli data.
 * @example
 * ```ts
 * import { brotliCompressSync, brotliDecompressSync } from "zlib";
 *
 * const br = brotliCompressSync("data");
 * const plain = brotliDecompressSync(br).toString("utf8");
 * ```
 */
export function brotliDecompressSync(data: InputType, options?: OutputOptions): Buffer {
  return run(UNBROTLI, data, options);
}

/**
 * Computes an unsigned 32-bit IEEE 802.3 CRC-32 checksum for `data`.
 *
 * Pass the previous checksum as `value` to compute a running CRC-32 across multiple
 * chunks without concatenating them in memory.
 *
 * @param data - Input string (UTF-8) or `Buffer`.
 * @param value - Optional initial CRC-32 value for incremental hashing (defaults to `0`).
 * @returns Unsigned 32-bit CRC-32 checksum.
 * @example
 * ```ts
 * import { crc32 } from "zlib";
 *
 * let crc = crc32("hello ");
 * crc = crc32("world", crc);
 * console.log(crc.toString(16));
 * ```
 */
export function crc32(data: InputType, value?: number): number {
  const init = value !== undefined ? value : 0;
  return _zlib.crc32(_bytesOf(data), init);
}

/**
 * Asynchronously compresses `data` using Gzip and invokes `callback` with the result.
 *
 * Uses the default compression level (`-1`). On error, `callback` is invoked with the
 * `Error` as its first argument and an empty `Buffer` as its second.
 *
 * @param data - Input string (UTF-8) or `Buffer`.
 * @param callback - Error-first callback receiving `(err, compressedBuffer)`.
 * @example
 * ```ts
 * import { gzip, gunzip } from "zlib";
 *
 * gzip("hello async", (err, compressed) => {
 *   if (err) throw err;
 *   gunzip(compressed, (err2, plain) => {
 *     if (err2) throw err2;
 *     console.log(plain.toString("utf8"));
 *   });
 * });
 * ```
 */
export function gzip(data: InputType, callback: ZlibCallback): void;
export function gzip(data: InputType, options: ZlibOptions, callback: ZlibCallback): void;
export function gzip(data: InputType, options: ZlibOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(GZIP, data, options, callback);
}

/**
 * Asynchronously decompresses a Gzip `Buffer` and invokes `callback` with the result.
 *
 * If `data` is invalid Gzip input, `callback` receives the decompression `Error`.
 *
 * @param data - Gzip-encoded `Buffer`.
 * @param callback - Error-first callback receiving `(err, decompressedBuffer)`.
 * @example
 * ```ts
 * import { gzipSync, gunzip } from "zlib";
 *
 * const gz = gzipSync("hello");
 * gunzip(gz, (err, buf) => {
 *   if (!err) console.log(buf.toString("utf8"));
 * });
 * ```
 */
export function gunzip(data: InputType, callback: ZlibCallback): void;
export function gunzip(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function gunzip(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(GUNZIP, data, options, callback);
}

/**
 * Asynchronously compresses `data` using zlib Deflate and invokes `callback` with the result.
 *
 * @param data - Input string (UTF-8) or `Buffer`.
 * @param callback - Error-first callback receiving `(err, compressedBuffer)`.
 * @example
 * ```ts
 * import { deflate, inflate } from "zlib";
 *
 * deflate("hello", (err, compressed) => {
 *   if (err) throw err;
 *   inflate(compressed, (err2, out) => {
 *     if (!err2) console.log(out.toString("utf8"));
 *   });
 * });
 * ```
 */
export function deflate(data: InputType, callback: ZlibCallback): void;
export function deflate(data: InputType, options: ZlibOptions, callback: ZlibCallback): void;
export function deflate(data: InputType, options: ZlibOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(DEFLATE, data, options, callback);
}

/**
 * Asynchronously decompresses a zlib Deflate `Buffer` and invokes `callback` with the result.
 *
 * @param data - Deflate-encoded `Buffer`.
 * @param callback - Error-first callback receiving `(err, decompressedBuffer)`.
 * @example
 * ```ts
 * import { deflateSync, inflate } from "zlib";
 *
 * inflate(deflateSync("hello"), (err, out) => {
 *   if (!err) console.log(out.toString("utf8"));
 * });
 * ```
 */
export function inflate(data: InputType, callback: ZlibCallback): void;
export function inflate(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function inflate(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(INFLATE, data, options, callback);
}

/**
 * Asynchronously compresses `data` using raw Deflate and invokes `callback` with the result.
 *
 * @param data - Input string (UTF-8) or `Buffer`.
 * @param callback - Error-first callback receiving the compressed `Buffer`.
 */
export function deflateRaw(data: InputType, callback: ZlibCallback): void;
export function deflateRaw(data: InputType, options: ZlibOptions, callback: ZlibCallback): void;
export function deflateRaw(data: InputType, options: ZlibOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(DEFLATE_RAW, data, options, callback);
}

/**
 * Asynchronously decompresses a raw Deflate `Buffer` and invokes `callback` with the result.
 *
 * @param data - Raw Deflate-encoded `Buffer`.
 * @param callback - Error-first callback receiving the decompressed `Buffer`.
 */
export function inflateRaw(data: InputType, callback: ZlibCallback): void;
export function inflateRaw(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function inflateRaw(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(INFLATE_RAW, data, options, callback);
}

/**
 * Asynchronously decompresses a Gzip or Deflate `Buffer` and invokes `callback` with the result.
 *
 * @param data - Gzip- or Deflate-encoded `Buffer`.
 * @param callback - Error-first callback receiving the decompressed `Buffer`.
 */
export function unzip(data: InputType, callback: ZlibCallback): void;
export function unzip(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function unzip(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(UNZIP, data, options, callback);
}

/**
 * Asynchronously compresses `data` using Brotli and invokes `callback` with the result.
 *
 * Uses the default Brotli quality and window size (`lgwin: 22`).
 *
 * @param data - Input string (UTF-8) or `Buffer`.
 * @param callback - Error-first callback receiving `(err, compressedBuffer)`.
 * @example
 * ```ts
 * import { brotliCompress, brotliDecompress } from "zlib";
 *
 * brotliCompress("hello brotli", (err, br) => {
 *   if (err) throw err;
 *   brotliDecompress(br, (err2, plain) => {
 *     if (!err2) console.log(plain.toString("utf8"));
 *   });
 * });
 * ```
 */
export function brotliCompress(data: InputType, callback: ZlibCallback): void;
export function brotliCompress(data: InputType, options: BrotliOptions, callback: ZlibCallback): void;
export function brotliCompress(data: InputType, options: BrotliOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(BROTLI, data, options, callback);
}

/**
 * Asynchronously decompresses a Brotli `Buffer` and invokes `callback` with the result.
 *
 * @param data - Brotli-encoded `Buffer`.
 * @param callback - Error-first callback receiving `(err, decompressedBuffer)`.
 * @example
 * ```ts
 * import { brotliCompressSync, brotliDecompress } from "zlib";
 *
 * brotliDecompress(brotliCompressSync("hello"), (err, out) => {
 *   if (!err) console.log(out.toString("utf8"));
 * });
 * ```
 */
export function brotliDecompress(data: InputType, callback: ZlibCallback): void;
export function brotliDecompress(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function brotliDecompress(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(UNBROTLI, data, options, callback);
}

/**
 * Synchronously compresses `data` using Zstandard (RFC 8878).
 *
 * @param data - Input string (UTF-8) or bytes to compress.
 * @param options - Optional compression `level` (`3` by default).
 * @returns Zstandard-compressed `Buffer`.
 * @example
 * ```ts
 * import { zstdCompressSync, zstdDecompressSync } from "zlib";
 *
 * const z = zstdCompressSync("hello world", { level: 19 });
 * console.log(zstdDecompressSync(z).toString("utf8")); // "hello world"
 * ```
 */
export function zstdCompressSync(data: InputType, options?: ZstdOptions): Buffer {
  return run(ZSTD, data, options);
}

/**
 * Synchronously decompresses Zstandard-compressed bytes.
 *
 * @throws {Error} If `data` is not valid Zstandard data.
 */
export function zstdDecompressSync(data: InputType, options?: OutputOptions): Buffer {
  return run(UNZSTD, data, options);
}

/** Compresses `data` using Zstandard in the background, then calls `callback`. */
export function zstdCompress(data: InputType, callback: ZlibCallback): void;
export function zstdCompress(data: InputType, options: ZstdOptions, callback: ZlibCallback): void;
export function zstdCompress(data: InputType, options: ZstdOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(ZSTD, data, options, callback);
}

/** Decompresses Zstandard-compressed bytes in the background, then calls `callback`. */
export function zstdDecompress(data: InputType, callback: ZlibCallback): void;
export function zstdDecompress(data: InputType, options: OutputOptions, callback: ZlibCallback): void;
export function zstdDecompress(data: InputType, options: OutputOptions | ZlibCallback, callback?: ZlibCallback): void {
  start(UNZSTD, data, options, callback);
}

/**
 * `Transform` stream that buffers incoming chunks and applies a zlib or Brotli
 * compression/decompression operation when flushed.
 */
export class ZlibTransform extends Transform {
  _chunks: Buffer[] = [];
  _op: (input: InputType) => Buffer;

  /**
   * Creates a new `ZlibTransform` stream backed by the given buffer transform function.
   *
   * @param op - Synchronous compression or decompression function applied on flush.
   */
  constructor(op: (input: InputType) => Buffer) {
    super();
    this._op = op;
  }

  _transform(
    chunk: unknown,
    encoding: string,
    callback: (err?: Error | null, data?: unknown) => void
  ): void {
    const buf =
      chunk instanceof Buffer
        ? chunk
        : Buffer.from(String(chunk), encoding !== "" ? encoding : "utf8");
    this._chunks.push(buf);
    callback(null);
  }

  _flush(callback: (err?: Error | null, data?: unknown) => void): void {
    try {
      const combined = Buffer.concat(this._chunks);
      const out = this._op(combined);
      if (out.length > 0) {
        this.push(out);
      }
      callback(null);
    } catch (e) {
      callback(e);
    }
  }
}

/**
 * Creates a `Transform` stream that compresses written data with Gzip.
 *
 * Can be piped between readable and writable streams (e.g. file streams).
 *
 * @param options - Optional compression level settings (`0`–`9` or `-1` default).
 * @returns A Gzip {@link ZlibTransform} stream.
 * @example
 * ```ts
 * import { createGzip } from "zlib";
 * import { Buffer } from "buffer";
 *
 * const gzip = createGzip({ level: 6 });
 * const chunks: Buffer[] = [];
 * gzip.on("data", (chunk: Buffer) => chunks.push(chunk));
 * gzip.on("end", () => console.log("compressed bytes:", Buffer.concat(chunks).length));
 * gzip.write("hello ");
 * gzip.end("streamed world");
 * ```
 */
export function createGzip(options?: ZlibOptions): ZlibTransform {
  return new ZlibTransform((b: InputType) => gzipSync(b, options));
}

/**
 * Creates a `Transform` stream that decompresses Gzip data.
 *
 * Emits an `"error"` event if the piped input is not valid Gzip data.
 *
 * @returns A Gunzip {@link ZlibTransform} stream.
 * @example
 * ```ts
 * import { createGzip, createGunzip } from "zlib";
 *
 * const gzip = createGzip();
 * const gunzip = createGunzip();
 * gzip.pipe(gunzip);
 * gunzip.on("data", (chunk) => console.log(chunk.toString("utf8")));
 * gzip.end("round-trip payload");
 * ```
 */
export function createGunzip(): ZlibTransform {
  return new ZlibTransform((b: InputType) => gunzipSync(b));
}

/**
 * Creates a `Transform` stream that compresses written data with zlib Deflate.
 *
 * @param options - Optional compression level settings (`0`–`9` or `-1` default).
 * @returns A Deflate {@link ZlibTransform} stream.
 * @example
 * ```ts
 * import { createDeflate, createInflate } from "zlib";
 *
 * const deflate = createDeflate({ level: 6 });
 * const inflate = createInflate();
 * deflate.pipe(inflate);
 * inflate.on("data", (chunk) => console.log(chunk.toString("utf8")));
 * deflate.end("deflated text");
 * ```
 */
export function createDeflate(options?: ZlibOptions): ZlibTransform {
  return new ZlibTransform((b: InputType) => deflateSync(b, options));
}

/**
 * Creates a `Transform` stream that decompresses zlib Deflate data.
 *
 * @returns An Inflate {@link ZlibTransform} stream.
 */
export function createInflate(): ZlibTransform {
  return new ZlibTransform((b: InputType) => inflateSync(b));
}

/**
 * Creates a `Transform` stream that compresses written data with raw Deflate.
 *
 * @param options - Optional compression level settings.
 * @returns A raw Deflate {@link ZlibTransform} stream.
 */
export function createDeflateRaw(options?: ZlibOptions): ZlibTransform {
  return new ZlibTransform((b: InputType) => deflateRawSync(b, options));
}

/**
 * Creates a `Transform` stream that decompresses raw Deflate data.
 *
 * @returns A raw Inflate {@link ZlibTransform} stream.
 */
export function createInflateRaw(): ZlibTransform {
  return new ZlibTransform((b: InputType) => inflateRawSync(b));
}

/**
 * Creates a `Transform` stream that auto-detects and decompresses Gzip or Deflate data.
 *
 * @returns An Unzip {@link ZlibTransform} stream.
 */
export function createUnzip(): ZlibTransform {
  return new ZlibTransform((b: InputType) => unzipSync(b));
}

/**
 * Creates a `Transform` stream that compresses written data with Brotli.
 *
 * @param options - Optional Brotli `quality` (`0`–`11`) and `lgwin` window size settings.
 * @returns A Brotli compression {@link ZlibTransform} stream.
 * @example
 * ```ts
 * import { createBrotliCompress, createBrotliDecompress } from "zlib";
 *
 * const compress = createBrotliCompress({ quality: 4 });
 * const decompress = createBrotliDecompress();
 * compress.pipe(decompress);
 * decompress.on("data", (chunk) => console.log(chunk.toString("utf8")));
 * compress.end("brotli streamed payload");
 * ```
 */
export function createBrotliCompress(options?: BrotliOptions): ZlibTransform {
  return new ZlibTransform((b: InputType) => brotliCompressSync(b, options));
}

/**
 * Creates a `Transform` stream that decompresses Brotli data.
 *
 * @returns A Brotli decompression {@link ZlibTransform} stream.
 */
export function createBrotliDecompress(): ZlibTransform {
  return new ZlibTransform((b: InputType) => brotliDecompressSync(b));
}

/** Default export exposing all `zlib` functions and constants on a single object. */
export default {
  constants,
  gzipSync,
  gunzipSync,
  deflateSync,
  inflateSync,
  deflateRawSync,
  inflateRawSync,
  unzipSync,
  brotliCompressSync,
  brotliDecompressSync,
  crc32,
  gzip,
  gunzip,
  deflate,
  inflate,
  deflateRaw,
  inflateRaw,
  unzip,
  brotliCompress,
  brotliDecompress,
  zstdCompressSync,
  zstdDecompressSync,
  zstdCompress,
  zstdDecompress,
  createGzip,
  createGunzip,
  createDeflate,
  createInflate,
  createDeflateRaw,
  createInflateRaw,
  createUnzip,
  createBrotliCompress,
  createBrotliDecompress,
};
