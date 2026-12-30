import { subtle as s, SubtleCrypto, CryptoKey } from "crypto/web";
import { getRandomValues } from "crypto";
import { TextEncoder, TextDecoder } from "util";
const hex = (b: ArrayBuffer) => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
const enc = new TextEncoder();
async function fails(name: string, f: () => Promise<unknown>) { try { await f(); console.log(name, "NO ERROR"); } catch (e) { console.log(name, e.name); } }
async function run() {
  const msg = enc.encode("hello world");
  console.log("digest", hex(await s.digest("SHA-256", msg)));
  const h = await s.importKey("raw", enc.encode("key"), { name: "HMAC", hash: "SHA-256" }, true, ["sign", "verify"]);
  const sig = await s.sign("HMAC", h, msg); console.log("hmac", hex(sig), await s.verify("HMAC", h, sig, msg), JSON.stringify(await s.exportKey("jwk", h)));
  for (const name of ["AES-CBC", "AES-GCM", "AES-CTR"]) {
    const k = await s.generateKey({ name, length: 256 }, true, ["encrypt", "decrypt"]);
    const iv = getRandomValues(new Uint8Array(name === "AES-GCM" ? 12 : 16));
    const p = name === "AES-CTR" ? { name, counter: iv, length: 64 } : { name, iv };
    const c = await s.encrypt(p, k, msg); console.log(name, c.byteLength, new TextDecoder().decode(await s.decrypt(p, k, c)));
  }
  for (const namedCurve of ["P-256", "P-384", "P-521"]) {
    const kp = await s.generateKey({ name: "ECDSA", namedCurve }, true, ["sign", "verify"]);
    const a = { name: "ECDSA", hash: "SHA-256" }; const sg = await s.sign(a, kp.privateKey, msg);
    const jwk = await s.exportKey("jwk", kp.publicKey); const again = await s.importKey("jwk", jwk, { name: "ECDSA", namedCurve }, true, ["verify"]);
    const raw = await s.importKey("raw", await s.exportKey("raw", kp.publicKey), { name: "ECDSA", namedCurve }, true, ["verify"]);
    const pk = await s.importKey("pkcs8", await s.exportKey("pkcs8", kp.privateKey), { name: "ECDSA", namedCurve }, true, ["sign"]);
    const pj = await s.importKey("jwk", await s.exportKey("jwk", kp.privateKey), { name: "ECDSA", namedCurve }, true, ["sign"]);
    console.log(namedCurve, sg.byteLength, await s.verify(a, again, sg, msg), await s.verify(a, raw, sg, enc.encode("x")), await s.verify(a, raw, await s.sign(a, pk, msg), msg), await s.verify(a, raw, await s.sign(a, pj, msg), msg));
  }
  const ed = await s.generateKey("Ed25519", true, ["sign", "verify"]); const es = await s.sign("Ed25519", ed.privateKey, msg);
  console.log("ed", es.byteLength, await s.verify("Ed25519", ed.publicKey, es, msg), (await s.exportKey("raw", ed.publicKey)).byteLength, (await s.exportKey("jwk", ed.privateKey)).crv);
  const x1 = await s.generateKey("X25519", true, ["deriveBits", "deriveKey"]); const x2 = await s.generateKey("X25519", true, ["deriveBits"]);
  console.log("x25519", hex(await s.deriveBits({ name: "X25519", public: x2.publicKey }, x1.privateKey, 256)) === hex(await s.deriveBits({ name: "X25519", public: x1.publicKey }, x2.privateKey, null)));
  const rsa = await s.generateKey({ name: "RSA-PSS", modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]), hash: "SHA-256" }, true, ["sign", "verify"]);
  const rs = await s.sign({ name: "RSA-PSS", saltLength: 32 }, rsa.privateKey, msg);
  const rj = await s.importKey("jwk", await s.exportKey("jwk", rsa.privateKey), { name: "RSA-PSS", hash: "SHA-256" }, true, ["sign"]);
  console.log("rsa", rs.byteLength, await s.verify({ name: "RSA-PSS", saltLength: 32 }, rsa.publicKey, rs, msg), rsa.publicKey.algorithm.modulusLength, rj.algorithm.publicExponent, (await s.exportKey("jwk", rsa.publicKey)).alg);
  const oa = await s.importKey("spki", await s.exportKey("spki", rsa.publicKey), { name: "RSA-OAEP", hash: "SHA-256" }, true, ["encrypt"]);
  const op = await s.importKey("pkcs8", await s.exportKey("pkcs8", rsa.privateKey), { name: "RSA-OAEP", hash: "SHA-256" }, true, ["decrypt"]);
  console.log("oaep", new TextDecoder().decode(await s.decrypt({ name: "RSA-OAEP" }, op, await s.encrypt({ name: "RSA-OAEP" }, oa, msg))));
  const pw = await s.importKey("raw", enc.encode("password"), "PBKDF2", false, ["deriveBits", "deriveKey"]);
  console.log("pbkdf2", hex(await s.deriveBits({ name: "PBKDF2", salt: enc.encode("salt"), iterations: 1, hash: "SHA-256" }, pw, 256)));
  const hk = await s.importKey("raw", enc.encode("ikm"), "HKDF", false, ["deriveKey"]);
  const dk = await s.deriveKey({ name: "HKDF", salt: enc.encode("s"), info: enc.encode("i"), hash: "SHA-256" }, hk, { name: "AES-GCM", length: 256 }, true, ["encrypt"]);
  console.log("hkdf", hex(await s.exportKey("raw", dk)));
  const kw = await s.generateKey({ name: "AES-KW", length: 128 }, true, ["wrapKey", "unwrapKey"]);
  const w = await s.wrapKey("jwk", dk, kw, "AES-KW"); const u = await s.unwrapKey("jwk", w, kw, "AES-KW", "AES-GCM", true, ["encrypt"]);
  console.log("wrap", hex(await s.exportKey("raw", u)) === hex(await s.exportKey("raw", dk)));
  await fails("not extractable", () => s.exportKey("raw", pw)); await fails("usage", () => s.importKey("raw", msg, "PBKDF2", false, ["sign"]));
  await fails("alg", () => s.digest("MD5", msg)); await fails("len", () => s.generateKey({ name: "AES-GCM", length: 100 }, true, ["encrypt"])); await fails("data", () => s.importKey("spki", msg, { name: "ECDSA", namedCurve: "P-256" }, true, ["verify"]));
  console.log(String(s), h instanceof CryptoKey, SubtleCrypto.supports("encrypt", { name: "AES-GCM", iv: new Uint8Array(12) }));
}
await run();
