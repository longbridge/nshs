// Which exports a module names decides whether it gets Web Crypto.
import { Buffer } from "buffer";
import crypto, { Crc32, Crc32c, Md5, Sha1, Sha256, Sha384, Sha512, createHash, createHmac, webcrypto, crypto as c2 } from "crypto";
import * as all from "crypto";
const hex = (b: ArrayBuffer) => Array.from(new Uint8Array(b)).map((x) => x.toString(16).padStart(2, "0")).join("");
console.log(new Crc32().update("123456789").digest() === 0xcbf43926, new Crc32c().update("1234").update(Buffer.from("56789")).digest() === 0xe3069283, new Crc32().digest());
const c = new Crc32().update("abc"); console.log(c.digest(), c.digest(), c instanceof Crc32);
console.log(new Md5().update("a").digest("hex"), new Sha1().update("a").digest("hex"));
for (const [C, n] of [[Sha256, "sha256"], [Sha384, "sha384"], [Sha512, "sha512"]] as const) {
  console.log(new C().update("a").digest("hex") === createHash(n).update("a").digest("hex"), new C("k").update("a").digest("base64") === createHmac(n, "k").update("a").digest("base64"));
}
console.log(new crypto.Sha256().update("x").digest("hex").slice(0, 8), createHash("md-5").update("a").digest("hex"));
console.log(webcrypto === c2, webcrypto === crypto.webcrypto, all.webcrypto === c2, webcrypto.subtle === crypto.subtle, String(webcrypto), webcrypto.randomUUID().length, webcrypto.getRandomValues(new Uint8Array(4)).length);
const s = webcrypto.subtle; const data = Buffer.from("abc");
(async () => {
  for (const a of ["SHA-1", "SHA3-256", { name: "cSHAKE128", outputLength: 256, customization: Buffer.from("Email Signature") }, { name: "cSHAKE256", outputLength: 12, functionName: Buffer.from("f") }, { name: "TurboSHAKE128", outputLength: 256 }, { name: "TurboSHAKE256", outputLength: 512, domainSeparation: 7 }]) console.log(hex(await s.digest(a, data)));
  console.log(hex(await s.digest({ name: "cSHAKE128", outputLength: 256, customization: Buffer.from("Email Signature") }, new Uint8Array([0, 1, 2, 3]))));
  console.log(hex(await s.digest({ name: "TurboSHAKE128", outputLength: 256 }, new Uint8Array(0))));
  try { await s.digest("MD5", data); } catch (e) { console.log(e.name, e instanceof DOMException); }
})();
try { webcrypto.getRandomValues(new Float32Array(2)); } catch (e) { console.log(e.name, e.message); }

import { SubtleCrypto } from "crypto";
const iv = new Uint8Array(12);
const can: [string, any, any?][] = [
  ["digest", "SHA-256"], ["digest", "cSHAKE128"], ["digest", { name: "cSHAKE128", outputLength: 256 }],
  ["encrypt", { name: "AES-GCM", iv }], ["encrypt", "AES-GCM"], ["encrypt", { name: "AES-GCM", iv, tagLength: 7 }],
  ["generateKey", { name: "AES-GCM", length: 256 }], ["generateKey", { name: "AES-GCM", length: 100 }],
  ["sign", "Ed25519"], ["sign", "ECDSA"], ["sign", { name: "ECDSA", hash: "SHA-256" }], ["sign", "AES-KW"],
  ["deriveBits", { name: "HKDF", hash: "SHA-256", salt: iv, info: iv }, 256],
  ["deriveBits", { name: "HKDF", hash: "SHA-256", salt: iv, info: iv }, 3],
  ["deriveKey", { name: "PBKDF2", hash: "SHA-256", salt: iv, iterations: 1 }, { name: "AES-CBC", length: 128 }],
  ["wrapKey", "AES-KW", "HMAC"], ["wrapKey", "AES-KW", "HKDF"], ["getPublicKey", "ECDH"], ["getPublicKey", "HMAC"],
  ["encapsulateBits", "ML-KEM-768"], ["nothing", "HMAC"],
];
console.log(can.map(([operation, algorithm, more]) => (SubtleCrypto.supports(operation, algorithm, more) ? "y" : "n")).join(""));
