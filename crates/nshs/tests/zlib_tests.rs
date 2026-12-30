use nshs::{Vm, VmConfig};

fn run_both_modes(src: &str) {
    for jit in [false, true] {
        let mut vm = Vm::with_config(VmConfig {
            jit,
            ..VmConfig::default()
        });
        vm.register_extension(nshs::modules::zlib::entry).unwrap();
        vm.load("test.ts", src)
            .and_then(|()| vm.block_on_idle())
            .unwrap_or_else(|e| panic!("failed (jit={jit}): {e}"));
    }
}

#[test]
fn zlib_node_interop_and_roundtrip() {
    run_both_modes(
        r#"
import zlib, {
  gzipSync,
  gunzipSync,
  deflateSync,
  inflateSync,
  deflateRawSync,
  inflateRawSync,
  unzipSync,
  brotliCompressSync,
  brotliDecompressSync,
  brotliCompress,
  brotliDecompress,
  createGzip,
  createGunzip,
  createBrotliCompress,
  createBrotliDecompress,
  crc32,
  gzip,
  gunzip,
} from "zlib";
import { Buffer } from "buffer";
import assert from "assert";

const sample = "The quick brown fox jumps over the lazy dog. ".repeat(10);

// Exact Node.js v22.12.0 CRC-32
assert.strictEqual(crc32("hello world"), 222957957);
assert.strictEqual(crc32(" world", crc32("hello")), 222957957);

// Decompress exact payloads produced by Node.js v22.12.0 (gzip, deflate, raw, brotli)!
const nodeGzip = Buffer.from(
  "1f8b080000000000000a0bc94855282ccd4cce56482aca2fcf5348cbaf50c82acd2d2856c82f4b2d5228c94855c849acaa5448c94fd7530819553cf81403008b1809e8c2010000",
  "hex"
);
const nodeDeflate = Buffer.from(
  "789c0bc94855282ccd4cce56482aca2fcf5348cbaf50c82acd2d2856c82f4b2d5228c94855c849acaa5448c94fd7530819553cf8140300a4b3a187",
  "hex"
);
const nodeDeflateRaw = Buffer.from(
  "0bc94855282ccd4cce56482aca2fcf5348cbaf50c82acd2d2856c82f4b2d5228c94855c849acaa5448c94fd7530819553cf8140300",
  "hex"
);
const nodeBrotli = Buffer.from(
  "1bc101882c0e78d3d0955d9710bb172ba9cad092cc8cad415ce6f236c8199e9e0a7b830d387048206f24bd41a715ce1c1e27aa2938c279daa7c1",
  "hex"
);

assert.strictEqual(gunzipSync(nodeGzip).toString("utf8"), sample);
assert.strictEqual(inflateSync(nodeDeflate).toString("utf8"), sample);
assert.strictEqual(inflateRawSync(nodeDeflateRaw).toString("utf8"), sample);
assert.strictEqual(unzipSync(nodeGzip).toString("utf8"), sample);
assert.strictEqual(unzipSync(nodeDeflate).toString("utf8"), sample);
assert.strictEqual(brotliDecompressSync(nodeBrotli).toString("utf8"), sample);

// Compress & roundtrip with compression options
const gz = gzipSync(sample, { level: 9 });
assert.ok(gz.length < sample.length / 3);
assert.strictEqual(gunzipSync(gz).toString("utf8"), sample);

const br = brotliCompressSync(sample, { quality: 6 });
assert.ok(br.length < sample.length / 3);
assert.strictEqual(brotliDecompressSync(br).toString("utf8"), sample);

const df = deflateSync(sample);
assert.ok(df.length < sample.length / 3);
assert.strictEqual(inflateSync(df).toString("utf8"), sample);

const raw = deflateRawSync(sample);
assert.strictEqual(inflateRawSync(raw).toString("utf8"), sample);

// Empty input
assert.strictEqual(gunzipSync(gzipSync("")).toString("utf8"), "");
assert.strictEqual(inflateSync(deflateSync("")).toString("utf8"), "");
assert.strictEqual(brotliDecompressSync(brotliCompressSync("")).toString("utf8"), "");

// Streaming Transform pipelines (createGzip -> createGunzip, createBrotliCompress -> createBrotliDecompress)
let streamGzOut = Buffer.alloc(0);
const gzTx = createGzip();
const gunzTx = createGunzip();
gzTx.pipe(gunzTx);
gunzTx.on("data", (c: unknown) => {
  streamGzOut = Buffer.concat([streamGzOut, c instanceof Buffer ? c : Buffer.from(String(c), "utf8")]);
});
gzTx.write("stream part 1 - ");
gzTx.end("stream part 2");

let streamBrOut = Buffer.alloc(0);
const brTx = createBrotliCompress();
const unbrTx = createBrotliDecompress();
brTx.pipe(unbrTx);
unbrTx.on("data", (c: unknown) => {
  streamBrOut = Buffer.concat([streamBrOut, c instanceof Buffer ? c : Buffer.from(String(c), "utf8")]);
});
brTx.end("brotli stream payload!");

// Async callback API (gzip + brotli)
let asyncDone = false;
let brotliDone = false;
gzip("async zlib test payload ".repeat(8), (err: Error | null, compressed: Buffer) => {
  assert.strictEqual(err, null);
  gunzip(compressed, (err2: Error | null, plain: Buffer) => {
    assert.strictEqual(err2, null);
    assert.strictEqual(plain.toString("utf8"), "async zlib test payload ".repeat(8));
    asyncDone = true;
  });
});
brotliCompress("async brotli payload ".repeat(8), (err: Error | null, compressed: Buffer) => {
  assert.strictEqual(err, null);
  brotliDecompress(compressed, (err2: Error | null, plain: Buffer) => {
    assert.strictEqual(err2, null);
    assert.strictEqual(plain.toString("utf8"), "async brotli payload ".repeat(8));
    brotliDone = true;
  });
});

setTimeout(() => {
  assert.strictEqual(asyncDone, true);
  assert.strictEqual(brotliDone, true);
  assert.strictEqual(streamGzOut.toString("utf8"), "stream part 1 - stream part 2");
  assert.strictEqual(streamBrOut.toString("utf8"), "brotli stream payload!");
}, 100);
assert.strictEqual(zlib.constants.Z_BEST_COMPRESSION, 9);
assert.strictEqual(zlib.constants.BROTLI_DEFAULT_QUALITY, 11);
"#,
    );
}

/// Zstandard, `maxOutputLength`, and callbacks with and without options.
#[test]
fn zstd_output_limits_and_callbacks() {
    run_both_modes(
        r#"
import zlib, * as all from "zlib";
import { Buffer } from "buffer";
import assert from "assert";

assert.strictEqual(
  zlib.zstdCompressSync("hello hello hello", { level: 19 }).toString("hex"),
  "28b52ffd00686d00003868656c6c6f20680100d98a11"
);
assert.strictEqual(zlib.gzipSync, all.gzipSync);

const packed = [
  zlib.gzipSync("hello"), zlib.deflateSync("hello"), zlib.deflateRawSync("hello"),
  zlib.brotliCompressSync("hello"), zlib.zstdCompressSync("hello"),
];
const unpack = [
  zlib.gunzipSync, zlib.inflateSync, zlib.inflateRawSync, zlib.brotliDecompressSync, zlib.zstdDecompressSync,
];
function message(f: () => unknown): string {
  try {
    f();
  } catch (e) {
    return `${e.name}: ${e.message}`;
  }
  return "none";
}
for (let i = 0; i < 5; i++) {
  assert.strictEqual(unpack[i](packed[i], { maxOutputLength: 5 }).toString(), "hello");
  const over = message(() => unpack[i](packed[i], { maxOutputLength: 4 }));
  assert.strictEqual(over, "RangeError: Cannot create a Buffer larger than 4 bytes");
  assert.ok(message(() => unpack[i](Buffer.from([1, 2, 3]))).startsWith("Error: "));
}
assert.ok(message(() => zlib.gzipSync("a", { maxOutputLength: -1 })).startsWith("RangeError"));
assert.ok(message(() => zlib.gzipSync("a", { maxOutputLength: NaN })).startsWith("RangeError"));
assert.ok(message(() => zlib.gzipSync("a", { maxOutputLength: "1" as any })).startsWith("TypeError"));

const seen: string[] = [];
zlib.zstdCompress("hello", { level: 1 }, (e, z) => {
  assert.strictEqual(e, null);
  zlib.zstdDecompress(z, (e, out) => seen.push(`${e} ${out}`));
  zlib.zstdDecompress(z, { maxOutputLength: 3 }, (e, out) => {
    assert.ok(e instanceof RangeError);
    assert.strictEqual(out, undefined);
    seen.push("over");
  });
});
seen.push("after");
setTimeout(() => {
  assert.deepStrictEqual(seen.sort(), ["after", "null hello", "over"]);
}, 300);
"#,
    );
}
