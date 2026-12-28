export {};
const u = new Uint8Array([1, 2, 250, 255, 7]);
console.log(u.toBase64(), u.toHex(), u.toBase64({ alphabet: "base64url", omitPadding: true }));
console.log(Uint8Array.fromBase64("AQL6/wc="), Uint8Array.fromHex("ff00aB"), Uint8Array.fromBase64(" AQ L6 _wc", { alphabet: "base64url" }));
const t = new Uint8Array(4);
console.log(t.setFromBase64("AQL6/wc="), t, t.setFromHex("0a0b"), t);
for (const s of ["A", "AQ=", "A*==", "AQL6=", "AQ==A"]) { try { console.log(Uint8Array.fromBase64(s)); } catch (e) { console.log((e as Error).name); } }
try { Uint8Array.fromBase64("AR==", { lastChunkHandling: "strict" }); } catch (e) { console.log((e as Error).name); }
console.log(Uint8Array.fromBase64("AQIDBA", { lastChunkHandling: "stop-before-partial" }));
const f = new Float16Array([1.1, -2.5, 65504, 70000, 1e-7, 5.960464477539063e-8, NaN]);
console.log(f, f.length, f[0], f.byteLength, Float16Array.from([1, 2]).map((x) => x * 2)[1]);
f[0] = 3.14159; console.log(f[0], [...f].length);
const d = new DataView(new ArrayBuffer(4)); d.setFloat16(0, 1.5); console.log(d.getFloat16(0), d.getUint16(0).toString(16));
console.log(Math.f16round(5.5), Math.f16round(1 / 3), Math.f16round(-0), Math.f16round(65519), Math.f16round(65520));
const b = new ArrayBuffer(4); new Uint8Array(b).set([1, 2, 3, 4]); const c = b.transfer(6);
console.log(b.detached, b.byteLength, c.byteLength, new Uint8Array(c), b.resizable, c.maxByteLength);
console.log(Error.isError(new TypeError("a")), Error.isError({ message: "a" }));
class MyErr extends Error { constructor(m: string) { super(m); Error.captureStackTrace(this, MyErr); this.name = "MyErr"; } }
console.log(new MyErr("q").toString());
console.log(Iterator.from([1, 2, 3]).map((x) => x + 1).toArray());
console.log(RegExp.escape("a.b*c d-é\n"));
const sy = Symbol("k"); console.log(sy.valueOf() === sy, u.valueOf() === u, { a: 1 }.valueOf());
