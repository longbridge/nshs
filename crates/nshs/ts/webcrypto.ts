/**
 * `crypto` with Web Crypto (`crypto.subtle`, `SubtleCrypto`, `CryptoKey`): what a module that names
 * one of those imports as `crypto`.
 *
 * AES (CBC, CTR, GCM, KW), ChaCha20-Poly1305, HMAC, RSA (OAEP, PSS, PKCS #1 v1.5), ECDSA and ECDH
 * (P-256, P-384, P-521), Ed25519, X25519, HKDF and PBKDF2.
 *
 * @module
 * @example
 * ```ts
 * import { subtle } from "crypto";
 *
 * const key = await subtle.generateKey({ name: "AES-GCM", length: 256 }, true, ["encrypt", "decrypt"]);
 * const iv = new Uint8Array(12);
 * const sealed = await subtle.encrypt({ name: "AES-GCM", iv }, key, new Uint8Array([1, 2, 3]));
 * ```
 */

// Keys are kept in one form: secret ones their bytes, private ones PKCS #8,
// public ones SPKI (both DER).
import * as native from "native:crypto";
import { Buffer, _bytesOf } from "buffer";
import {
  BinaryLike, Hash, Hmac, KeyObject, _CryptoModule, createHash, createHmac, getRandomValues, randomBytes, randomFill,
  randomFillSync, randomInt, randomUUID,
} from "crypto";

export * from "crypto";

/** Bytes: a buffer or a view of one. */
export type BufferSource = ArrayBuffer | ArrayBufferView;

export type KeyType = "private" | "public" | "secret";
export type KeyFormat = "jwk" | "pkcs8" | "raw" | "raw-private" | "raw-public" | "raw-secret" | "raw-seed" | "spki";
export type KeyUsage =
  | "encrypt" | "decrypt" | "sign" | "verify" | "deriveKey" | "deriveBits" | "wrapKey" | "unwrapKey"
  | "encapsulateKey" | "encapsulateBits" | "decapsulateKey" | "decapsulateBits";

export interface JsonWebKey {
  alg?: string;
  crv?: string;
  d?: string;
  dp?: string;
  dq?: string;
  e?: string;
  ext?: boolean;
  k?: string;
  key_ops?: string[];
  kty?: string;
  n?: string;
  p?: string;
  q?: string;
  qi?: string;
  use?: string;
  x?: string;
  y?: string;
}

/** An algorithm with its parameters: each operation reads those it needs. */
export interface Algorithm {
  name: string;
  hash?: string | { name: string };
  length?: number;
  iv?: BufferSource;
  additionalData?: BufferSource;
  tagLength?: number;
  counter?: BufferSource;
  label?: BufferSource;
  salt?: BufferSource;
  info?: BufferSource;
  iterations?: number;
  saltLength?: number;
  namedCurve?: string;
  modulusLength?: number;
  publicExponent?: Uint8Array;
  public?: CryptoKey;
  /** The bits of an extendable-output function (cSHAKE, TurboSHAKE). */
  outputLength?: number;
  functionName?: BufferSource;
  customization?: BufferSource;
  domainSeparation?: number;
}
export type AlgorithmIdentifier = string | Algorithm;

/** The algorithm of a key. */
export interface KeyAlgorithm {
  name: string;
  hash?: { name: string };
  length?: number;
  namedCurve?: string;
  modulusLength?: number;
  publicExponent?: Uint8Array;
}

export interface CryptoKeyPair {
  privateKey: CryptoKey;
  publicKey: CryptoKey;
}

/** Who makes keys: only this module. */
class Own {}
const own = new Own();

export class CryptoKey {
  readonly type: KeyType;
  readonly extractable: boolean;
  readonly algorithm: KeyAlgorithm;
  readonly usages: KeyUsage[];
  __bytes: u8[];
  constructor(by: Own, type: KeyType, extractable: boolean, algorithm: KeyAlgorithm, usages: KeyUsage[], bytes: u8[]) {
    if (by !== own) throw new TypeError("Illegal constructor");
    this.type = type;
    this.extractable = extractable;
    this.algorithm = algorithm;
    this.usages = usages;
    this.__bytes = bytes;
  }
  get [Symbol.toStringTag](): string {
    return "CryptoKey";
  }
}

// ----- errors and small things -----

function makeError(message: string, name: string): Error {
  return new DOMException(message, name);
}

/** What a failure of the host's is not. */
const NAMED = [
  "NotSupportedError", "SyntaxError", "DataError", "InvalidAccessError", "OperationError", "TypeError",
];

function unsupported(what: string): Error {
  return makeError(`${what} is not supported`, "NotSupportedError");
}
function syntax(message: string): Error {
  return makeError(message, "SyntaxError");
}
function data(message: string): Error {
  return makeError(message, "DataError");
}
function access(message: string): Error {
  return makeError(message, "InvalidAccessError");
}
function failed(message: string): Error {
  return makeError(message, "OperationError");
}

/** `f()`, its failure an `OperationError` (a `DataError` when `reading`). */
function attempt<T>(f: () => T, reading: boolean = false): T {
  try {
    return f();
  } catch (e) {
    throw reading ? data(e.message) : failed(e.message);
  }
}

function buffer(bytes: u8[]): ArrayBuffer {
  return __adoptBytes(bytes);
}

function given(source: BufferSource | undefined, name: string): u8[] {
  if (source === undefined) throw new TypeError(`the algorithm has no ${name}`);
  return _bytesOf(source).slice();
}

function number(value: number | undefined, name: string): number {
  if (value === undefined) throw new TypeError(`the algorithm has no ${name}`);
  if (!Number.isInteger(value) || value < 0 || value > 0xffffffff) throw new TypeError(`${name} is out of range`);
  return value;
}

const NAMES = [
  "AES-CBC", "AES-CTR", "AES-GCM", "AES-KW", "ChaCha20-Poly1305", "ECDH", "ECDSA", "Ed25519", "HKDF", "HMAC", "PBKDF2",
  "RSA-OAEP", "RSA-PSS", "RSASSA-PKCS1-v1_5", "X25519",
];
const HASHES = ["SHA-1", "SHA-256", "SHA-384", "SHA-512", "SHA3-256", "SHA3-384", "SHA3-512"];

function named(name: string, among: string[]): string {
  const upper = String(name).toUpperCase();
  const found = among.find((n) => n.toUpperCase() === upper);
  if (found === undefined) throw unsupported(`the algorithm ${name}`);
  return found;
}

/** `algorithm` as an object with the standard's spelling of its name. */
function normalized(algorithm: AlgorithmIdentifier): Algorithm {
  if (typeof algorithm === "string") return { name: named(algorithm, NAMES) };
  if (algorithm.name === undefined) throw new TypeError("the algorithm has no name");
  return { ...algorithm, name: named(algorithm.name, NAMES) };
}

function hashOf(algorithm: Algorithm): string {
  const hash = algorithm.hash;
  if (hash === undefined) throw new TypeError("the algorithm has no hash");
  return named(typeof hash === "string" ? hash : hash.name, HASHES);
}

/** Its name for the host: `sha256`. */
function digestName(hash: string): string {
  return hash.startsWith("SHA3") ? hash.toLowerCase() : hash.replace("-", "").toLowerCase();
}

function curveOf(algorithm: Algorithm): string {
  const curve = algorithm.namedCurve;
  if (curve === undefined) throw new TypeError("the algorithm has no namedCurve");
  return named(curve, ["P-256", "P-384", "P-521"]);
}

function isAes(name: string): boolean {
  return name.startsWith("AES-");
}
function isRsa(name: string): boolean {
  return name.startsWith("RSA");
}
function isEdwards(name: string): boolean {
  return name === "Ed25519" || name === "X25519";
}

// ----- the uses of keys -----

const ALL_USAGES: KeyUsage[] = [
  "encrypt", "decrypt", "sign", "verify", "deriveKey", "deriveBits", "wrapKey", "unwrapKey",
  "encapsulateKey", "encapsulateBits", "decapsulateKey", "decapsulateBits",
];

/** The uses of a key of algorithm `name`. */
function usagesOf(name: string, type: KeyType): KeyUsage[] {
  switch (name) {
    case "AES-KW":
      return ["wrapKey", "unwrapKey"];
    case "HMAC":
      return ["sign", "verify"];
    case "HKDF":
    case "PBKDF2":
      return ["deriveKey", "deriveBits"];
    case "ECDH":
    case "X25519":
      return type === "private" ? ["deriveKey", "deriveBits"] : [];
    case "RSA-OAEP":
      return type === "private" ? ["decrypt", "unwrapKey"] : ["encrypt", "wrapKey"];
    case "AES-CBC":
    case "AES-CTR":
    case "AES-GCM":
    case "ChaCha20-Poly1305":
      return ["encrypt", "decrypt", "wrapKey", "unwrapKey"];
    default:
      return type === "private" ? ["sign"] : ["verify"];
  }
}

/** Those of `asked` in the standard's order; one not in `allowed` is an
 * error. */
function checkedUsages(asked: readonly KeyUsage[], allowed: KeyUsage[]): KeyUsage[] {
  for (const usage of asked) {
    if (!allowed.includes(usage)) throw syntax(`Invalid key usage '${usage}'`);
  }
  return ALL_USAGES.filter((usage) => asked.includes(usage));
}

/** `key` may be used for `usage` with algorithm `name`. */
function allow(key: CryptoKey, usage: KeyUsage, name: string): void {
  if (key.algorithm.name !== name) throw access(`the key is of ${key.algorithm.name}, not ${name}`);
  if (!key.usages.includes(usage)) throw access(`the key's usages do not include '${usage}'`);
}

// ----- keys as numbers -----

function packed(parts: u8[][]): u8[] {
  const out: u8[] = [];
  for (const part of parts) {
    let n: number = part.length;
    for (let i = 0; i < 4; i++) {
      out.push(u8(n & 255));
      n >>= 8;
    }
    for (const b of part) out.push(b);
  }
  return out;
}

function unpacked(all: u8[]): u8[][] {
  const out: u8[][] = [];
  let at: number = 0;
  while (at + 4 <= all.length) {
    const n = f64(all[at]) + f64(all[at + 1]) * 256 + f64(all[at + 2]) * 65536;
    out.push(all.slice(at + 4, at + 4 + n));
    at += 4 + n;
  }
  return out;
}

const DIGITS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

function toBase64url(bytes: u8[]): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 3) {
    const left = bytes.length - i;
    const v = f64(bytes[i]) * 65536 + (left > 1 ? f64(bytes[i + 1]) * 256 : 0) + (left > 2 ? f64(bytes[i + 2]) : 0);
    out += DIGITS.charAt((v >> 18) & 63) + DIGITS.charAt((v >> 12) & 63);
    if (left > 1) out += DIGITS.charAt((v >> 6) & 63);
    if (left > 2) out += DIGITS.charAt(v & 63);
  }
  return out;
}

function fromBase64url(text: string | undefined, name: string): u8[] {
  if (text === undefined) throw data(`the JWK has no "${name}"`);
  const out: u8[] = [];
  let bits = 0;
  let value = 0;
  for (const c of text) {
    const digit = DIGITS.indexOf(c);
    if (digit < 0) throw data(`"${name}" of the JWK is not base64url`);
    value = ((value << 6) | digit) & 0xffffff;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      out.push(u8((value >> bits) & 255));
    }
  }
  return out;
}

/** What `kind` of key the host makes for `algorithm`. */
function kindOf(algorithm: KeyAlgorithm): string {
  if (isRsa(algorithm.name)) return "rsa";
  return isEdwards(algorithm.name) ? algorithm.name.toLowerCase() : algorithm.namedCurve ?? "";
}

/** The key's algorithm as a JWK names it. */
function jwkAlgorithm(algorithm: KeyAlgorithm): string | undefined {
  const hash = algorithm.hash?.name.replace("SHA-", "") ?? "";
  switch (algorithm.name) {
    case "HMAC":
      return `HS${hash}`;
    case "RSASSA-PKCS1-v1_5":
      return `RS${hash}`;
    case "RSA-PSS":
      return `PS${hash}`;
    case "RSA-OAEP":
      return hash === "1" ? "RSA-OAEP" : `RSA-OAEP-${hash}`;
    case "ChaCha20-Poly1305":
      return "C20P";
    case "Ed25519":
      return "Ed25519";
    default:
      return isAes(algorithm.name) ? `A${algorithm.length}${algorithm.name.slice(4)}` : undefined;
  }
}

/** (The members in the order LLRT gives them.) */
function toJwk(key: CryptoKey): JsonWebKey {
  const algorithm = key.algorithm;
  const out: JsonWebKey = { key_ops: key.usages.slice(), ext: key.extractable };
  if (key.type === "secret") {
    out.kty = "oct";
    if (isAes(algorithm.name)) {
      out.k = toBase64url(key.__bytes);
      out.alg = jwkAlgorithm(algorithm);
    } else {
      out.alg = jwkAlgorithm(algorithm);
      out.k = toBase64url(key.__bytes);
    }
    return out;
  }
  const isPrivate = key.type === "private";
  const n = unpacked(attempt(() => native.keyNumbers(key.__bytes, isPrivate))).map(toBase64url);
  if (isRsa(algorithm.name)) {
    out.kty = "RSA";
    out.n = n[0];
    out.e = n[1];
    out.alg = jwkAlgorithm(algorithm);
    if (isPrivate) {
      out.d = n[2];
      out.p = n[3];
      out.q = n[4];
      out.dp = n[5];
      out.dq = n[6];
      out.qi = n[7];
    }
  } else if (isEdwards(algorithm.name)) {
    out.kty = "OKP";
    out.crv = algorithm.name;
    out.x = n[0];
    if (algorithm.name === "Ed25519") out.alg = jwkAlgorithm(algorithm);
    if (isPrivate) out.d = n[1];
  } else {
    out.kty = "EC";
    out.crv = algorithm.namedCurve;
    out.x = n[0];
    out.y = n[1];
    if (isPrivate) out.d = n[2];
  }
  return out;
}

/** The type and bytes of the key `jwk`, for `algorithm`. */
function fromJwk(jwk: JsonWebKey, algorithm: KeyAlgorithm): { type: KeyType; bytes: u8[] } {
  const name = algorithm.name;
  const secret = isAes(name) || name === "HMAC" || name === "ChaCha20-Poly1305";
  const kty = secret ? "oct" : isRsa(name) ? "RSA" : isEdwards(name) ? "OKP" : "EC";
  if (jwk.kty !== kty) throw data(`the JWK's "kty" is not "${kty}"`);
  if (secret) return { type: "secret", bytes: fromBase64url(jwk.k, "k") };
  const crv = isEdwards(name) ? name : algorithm.namedCurve;
  if (crv !== undefined && jwk.crv !== crv) throw data(`the JWK's "crv" is not "${crv}"`);
  const numbers = kty === "RSA" ? [fromBase64url(jwk.n, "n"), fromBase64url(jwk.e, "e")] : [fromBase64url(jwk.x, "x")];
  if (kty === "EC") numbers.push(fromBase64url(jwk.y, "y"));
  const isPrivate = jwk.d !== undefined;
  if (isPrivate) {
    numbers.push(fromBase64url(jwk.d, "d"));
    if (kty === "RSA") numbers.push(fromBase64url(jwk.p, "p"), fromBase64url(jwk.q, "q"));
  }
  const bytes = attempt(() => native.keyFromNumbers(kindOf(algorithm), packed(numbers)), true);
  return { type: isPrivate ? "private" : "public", bytes };
}

// ----- the operations -----

/** `algorithm`'s key algorithm for a key made or imported with it. */
function keyAlgorithm(algorithm: Algorithm): KeyAlgorithm {
  const name = algorithm.name;
  if (isRsa(name) || name === "HMAC") return { name, hash: { name: hashOf(algorithm) } };
  if (name === "ECDH" || name === "ECDSA") return { name, namedCurve: curveOf(algorithm) };
  return { name };
}

/** The length in bits of a new key, or of one derived. */
function secretLength(algorithm: Algorithm): number | null {
  const name = algorithm.name;
  if (name === "HMAC") {
    if (algorithm.length !== undefined) {
      if (algorithm.length === 0) throw failed("the key's length is 0");
      return number(algorithm.length, "length");
    }
    const hash = hashOf(algorithm);
    if (hash.startsWith("SHA3")) return hash === "SHA3-256" ? 1088 : hash === "SHA3-384" ? 832 : 576;
    return hash === "SHA-1" || hash === "SHA-256" ? 512 : 1024;
  }
  if (name === "ChaCha20-Poly1305") return 256;
  if (!isAes(name)) return null;
  const length = number(algorithm.length, "length");
  if (length !== 128 && length !== 192 && length !== 256) {
    throw failed("AES keys have 128, 192 or 256 bits");
  }
  return length;
}

function secretKey(algorithm: Algorithm, extractable: boolean, usages: readonly KeyUsage[], bytes: u8[]): CryptoKey {
  const name = algorithm.name;
  const found = checkedUsages(usages, usagesOf(name, "secret"));
  if (found.length === 0) throw syntax("Key usages empty");
  const out = keyAlgorithm(algorithm);
  if (name === "HMAC") {
    if (bytes.length === 0) throw data("the key is empty");
    out.length = algorithm.length ?? bytes.length * 8;
  } else if (isAes(name)) {
    if (bytes.length !== 16 && bytes.length !== 24 && bytes.length !== 32) {
      throw data("AES keys have 128, 192 or 256 bits");
    }
    out.length = bytes.length * 8;
  } else if (name === "ChaCha20-Poly1305") {
    if (bytes.length !== 32) throw data("ChaCha20-Poly1305 keys have 256 bits");
  }
  return new CryptoKey(own, "secret", extractable, out, found, bytes);
}

function rsaNumbers(algorithm: KeyAlgorithm, bytes: u8[], isPrivate: boolean): void {
  const [n, e] = unpacked(attempt(() => native.keyNumbers(bytes, isPrivate), true));
  algorithm.modulusLength = n.length * 8;
  algorithm.publicExponent = new Uint8Array(buffer(e));
}

function publicOf(algorithm: KeyAlgorithm, bytes: u8[]): u8[] {
  const count = isEdwards(algorithm.name) ? 1 : 2;
  const numbers = unpacked(attempt(() => native.keyNumbers(bytes, true)));
  return native.keyFromNumbers(kindOf(algorithm), packed(numbers.slice(0, count)));
}

/** `bytes` xor'd to the front with `length` bits only. */
function cut(bytes: u8[], length: number): u8[] {
  const out = bytes.slice(0, Math.ceil(length / 8));
  const rest = length % 8;
  if (rest !== 0) out[out.length - 1] = u8(f64(out[out.length - 1]) & (0xff << (8 - rest)) & 0xff);
  return out;
}

/** `data` enciphered (or deciphered) by `key`. */
function crypt(algorithm: Algorithm, key: CryptoKey, bytes: u8[], encrypt: boolean): u8[] {
  const name = algorithm.name;
  const secret = key.__bytes;
  if (name === "RSA-OAEP") {
    if (key.type !== (encrypt ? "public" : "private")) throw access(`the key is ${key.type}`);
    const label: u8[] = algorithm.label === undefined ? [] : _bytesOf(algorithm.label);
    const hash = digestName(key.algorithm.hash!.name);
    return attempt(() =>
      encrypt
        ? native.publicEncrypt(secret, "der", bytes, 4, hash, label)
        : native.privateDecrypt(secret, "der", bytes, 4, hash, label),
    );
  }
  if (name === "AES-KW") {
    if (bytes.length % 8 !== 0) throw failed("AES-KW takes multiples of 8 bytes");
    const iv: u8[] = [0xa6, 0xa6, 0xa6, 0xa6, 0xa6, 0xa6, 0xa6, 0xa6];
    const cipher = `aes${secret.length * 8}-wrap`;
    return attempt(() =>
      encrypt
        ? native.cipherEncrypt(cipher, secret, iv, bytes, [], false, 0).slice(1)
        : native.cipherDecrypt(cipher, secret, iv, bytes, [], [], false),
    );
  }
  if (name === "AES-CTR") {
    const counter = given(algorithm.counter, "counter");
    const width = number(algorithm.length, "length");
    if (counter.length !== 16 || width < 1 || width > 128) {
      throw failed("the counter is 16 bytes, its length 1 to 128 bits");
    }
    return attempt(() => native.aesCtr(secret, counter, width, bytes));
  }
  const iv = given(algorithm.iv, "iv");
  if (name === "AES-CBC") {
    if (iv.length !== 16) throw failed("the iv is 16 bytes");
    const cipher = `aes-${secret.length * 8}-cbc`;
    return attempt(() =>
      encrypt
        ? native.cipherEncrypt(cipher, secret, iv, bytes, [], true, 0).slice(1)
        : native.cipherDecrypt(cipher, secret, iv, bytes, [], [], true),
    );
  }
  if (name !== "AES-GCM" && name !== "ChaCha20-Poly1305") throw unsupported(`encryption by ${name}`);
  const aad: u8[] = algorithm.additionalData === undefined ? [] : _bytesOf(algorithm.additionalData);
  const tagLength = algorithm.tagLength ?? 128;
  const lengths = name === "AES-GCM" ? [32, 64, 96, 104, 112, 120, 128] : [128];
  if (!lengths.includes(tagLength)) throw failed("the tagLength is not one allowed");
  if (name === "ChaCha20-Poly1305" && iv.length !== 12) throw failed("the iv is 12 bytes");
  const tag = tagLength / 8;
  const cipher = name === "AES-GCM" ? `aes-${secret.length * 8}-gcm` : "chacha20-poly1305";
  if (encrypt) {
    const sealed = attempt(() => native.cipherEncrypt(cipher, secret, iv, bytes, aad, true, tag));
    // (The host's: the tag's length, the tag, the text.)
    const n = sealed[0];
    return sealed.slice(1 + n).concat(sealed.slice(1, 1 + n));
  }
  if (bytes.length < tag) throw failed("the data is shorter than its tag");
  const split = bytes.length - tag;
  return attempt(() => native.cipherDecrypt(cipher, secret, iv, bytes.slice(0, split), aad, bytes.slice(split), true));
}

/** `count` bits from `key` (`null`: as many as there are). */
async function derive(algorithm: Algorithm, key: CryptoKey, count: number | null): Promise<u8[]> {
  const name = algorithm.name;
  if (name === "ECDH" || name === "X25519") {
    const other = algorithm.public;
    if (other === undefined) throw new TypeError("the algorithm has no public key");
    if (key.type !== "private" || other.type !== "public") throw access("the keys are not a private and a public one");
    if (other.algorithm.name !== name || other.algorithm.namedCurve !== key.algorithm.namedCurve) {
      throw access("the keys are not of one algorithm and curve");
    }
    const secret = attempt(() => native.diffieHellman(key.__bytes, "der", other.__bytes, "der"));
    if (name === "X25519" && secret.every((b) => b === 0)) throw failed("the public key is weak");
    if (count === null) return secret;
    if (count > secret.length * 8) throw failed("the secret has fewer bits");
    return cut(secret, count);
  }
  const hash = digestName(hashOf(algorithm));
  const salt = given(algorithm.salt, "salt");
  if (count === null || count % 8 !== 0) throw failed("the length is not whole bytes");
  try {
    if (name === "HKDF") return native.hkdfSync(hash, key.__bytes, salt, given(algorithm.info, "info"), count / 8);
    const iterations = number(algorithm.iterations, "iterations");
    if (iterations === 0) throw failed("iterations is 0");
    return await native.pbkdf2Async(key.__bytes, salt, iterations, count / 8, hash);
  } catch (e) {
    throw NAMED.includes(e.name) ? e : failed(e.message);
  }
}

function exported(format: KeyFormat, key: CryptoKey): u8[] | JsonWebKey {
  if (!key.extractable) throw access("the key is not extractable");
  const name = key.algorithm.name;
  if (name === "HKDF" || name === "PBKDF2") throw unsupported(`exporting keys of ${name}`);
  if (format === "jwk") return toJwk(key);
  const wanted: Record<string, string> = { spki: "public", pkcs8: "private", "raw-public": "public", "raw-private": "private", "raw-secret": "secret" };
  const type = format === "raw" ? (key.type === "secret" ? "secret" : "public") : wanted[format];
  if (type === undefined) throw unsupported(`the format ${format}`);
  if (type !== key.type) throw access(`the key is ${key.type}`);
  if (format === "spki" || format === "pkcs8" || type === "secret") return key.__bytes.slice();
  if (isRsa(name)) throw unsupported(`the format ${format} of ${name}`);
  const numbers = unpacked(attempt(() => native.keyNumbers(key.__bytes, type === "private")));
  if (type === "private") return numbers[numbers.length - 1];
  if (numbers.length === 1) return numbers[0];
  const point: u8[] = [4];
  return point.concat(numbers[0], numbers[1]);
}

function imported(
  format: KeyFormat,
  source: u8[] | JsonWebKey,
  asked: AlgorithmIdentifier,
  extractable: boolean,
  usages: readonly KeyUsage[],
): CryptoKey {
  const algorithm = normalized(asked);
  const name = algorithm.name;
  const isRaw = format === "raw" || format === "raw-secret";
  if (name === "HKDF" || name === "PBKDF2") {
    if (!isRaw || !Array.isArray(source)) throw unsupported(`the format ${format} of ${name}`);
    if (extractable) throw syntax(`keys of ${name} are never extractable`);
    return secretKey(algorithm, false, usages, source as u8[]);
  }
  const out = keyAlgorithm(algorithm);
  let type: KeyType;
  let bytes: u8[];
  if (format === "jwk") {
    if (Array.isArray(source)) throw new TypeError("the key is not a JWK");
    const jwk = source as JsonWebKey;
    if (jwk.ext === false && extractable) throw data("the JWK is not extractable");
    const ops = jwk.key_ops;
    if (ops !== undefined && usages.some((usage) => !ops.includes(usage))) throw data("the JWK is not for these usages");
    const key = fromJwk(jwk, out);
    type = key.type;
    bytes = key.bytes;
    const alg = type === "secret" && isAes(name) ? `A${bytes.length * 8}${name.slice(4)}` : jwkAlgorithm(out);
    if (jwk.alg !== undefined && alg !== undefined && jwk.alg !== alg && !(name === "Ed25519" && jwk.alg === "EdDSA")) {
      throw data(`the JWK's "alg" is not "${alg}"`);
    }
  } else {
    if (!Array.isArray(source)) throw new TypeError("the key is not a BufferSource");
    const given = source as u8[];
    if (isAes(name) || name === "HMAC" || name === "ChaCha20-Poly1305") {
      if (!isRaw) throw unsupported(`the format ${format} of ${name}`);
      type = "secret";
      bytes = given;
    } else if (format === "spki" || format === "pkcs8") {
      type = format === "spki" ? "public" : "private";
      const isPrivate = type === "private";
      const [, kind, , curve] = attempt(() => native.inspectKey(given, isPrivate, "der"), true).split("|");
      const curves: Record<string, string> = { prime256v1: "P-256", secp384r1: "P-384", secp521r1: "P-521" };
      const found = kind === "ec" ? curves[curve] : kind;
      if (found !== kindOf(out)) throw data(`the key is not one of ${name}`);
      bytes = given;
    } else {
      if (isRsa(name) || format === "raw-secret" || format === "raw-seed") throw unsupported(`the format ${format} of ${name}`);
      type = "public";
      bytes = attempt(
        () => (isEdwards(name) ? native.keyFromNumbers(kindOf(out), packed([given])) : native.keyFromPoint(kindOf(out), given)),
        true,
      );
    }
  }
  if (type === "secret") return secretKey(algorithm, extractable, usages, bytes);
  const found = checkedUsages(usages, usagesOf(name, type));
  if (type === "private" && found.length === 0) throw syntax("Key usages empty");
  if (isRsa(name)) rsaNumbers(out, bytes, type === "private");
  return new CryptoKey(own, type, extractable, out, found, bytes);
}

const EXTENDABLE = ["cSHAKE128", "cSHAKE256", "TurboSHAKE128", "TurboSHAKE256"];

/** The digest of `bytes` by `asked`. */
function digested(asked: AlgorithmIdentifier, bytes: u8[]): u8[] {
  const algorithm: Algorithm = typeof asked === "string" ? { name: asked } : asked;
  const name = named(algorithm.name, HASHES.concat(EXTENDABLE));
  if (!EXTENDABLE.includes(name)) return native.hash(digestName(name), bytes, -1);
  const bits = number(algorithm.outputLength, "outputLength");
  const turbo = name.startsWith("Turbo");
  if (turbo && (bits === 0 || bits % 8 !== 0)) throw failed("TurboSHAKE outputLength must be a positive multiple of 8");
  if (!turbo && bits > 0xfffffff8) throw failed("Invalid cSHAKE outputLength");
  const domain = algorithm.domainSeparation ?? 0x1f;
  if (turbo && !(domain >= 1 && domain <= 0x7f)) throw failed("Invalid TurboSHAKE domainSeparation");
  const part = (source: BufferSource | undefined): u8[] => (source === undefined || turbo ? [] : _bytesOf(source));
  return attempt(() =>
    native.xof(name.toLowerCase(), bits, part(algorithm.functionName), part(algorithm.customization), domain, bytes),
  );
}

/** Whether `operation` works with `asked` and its parameters; throws or
 * returns false when it does not. */
function supported(operation: string, asked: AlgorithmIdentifier, more?: number | null | AlgorithmIdentifier): boolean {
  if (operation === "digest") return digested(asked, []).length >= 0;
  const algorithm = normalized(asked);
  const name = algorithm.name;
  const other = typeof more === "string" || (typeof more === "object" && more !== null) ? more : null;
  const secret = isAes(name) || name === "HMAC" || name === "ChaCha20-Poly1305";
  switch (operation) {
    case "generateKey": {
      if (name === "HKDF" || name === "PBKDF2") return false;
      keyAlgorithm(algorithm);
      secretLength(algorithm);
      return !isRsa(name) || (number(algorithm.modulusLength, "modulusLength") >= 1024 && algorithm.publicExponent !== undefined);
    }
    case "importKey":
      keyAlgorithm(algorithm);
      return true;
    case "exportKey":
      return name !== "HKDF" && name !== "PBKDF2";
    case "getPublicKey":
      return !secret && name !== "HKDF" && name !== "PBKDF2";
    case "sign":
    case "verify":
      if (name === "ECDSA") hashOf(algorithm);
      if (name === "RSA-PSS") number(algorithm.saltLength, "saltLength");
      return usagesOf(name, "private").includes("sign");
    case "wrapKey":
    case "unwrapKey":
      if (other !== null && !supported(operation === "wrapKey" ? "exportKey" : "importKey", other)) return false;
      return name === "AES-KW" || supported("encrypt", algorithm);
    case "encrypt":
    case "decrypt": {
      if (name === "RSA-OAEP") return true;
      if (name === "AES-KW" || !usagesOf(name, "secret").includes("encrypt")) return false;
      if (name === "AES-CTR") {
        const width = number(algorithm.length, "length");
        return given(algorithm.counter, "counter").length === 16 && width >= 1 && width <= 128;
      }
      const tag = algorithm.tagLength ?? 128;
      if (name === "AES-CBC") return given(algorithm.iv, "iv").length === 16;
      if (name === "AES-GCM" && ![32, 64, 96, 104, 112, 120, 128].includes(tag)) return false;
      return given(algorithm.iv, "iv").length === 12 && (name === "AES-GCM" || tag === 128);
    }
    case "deriveKey": {
      if (other === null) return false;
      const made = normalized(other);
      keyAlgorithm(made);
      const length = made.name === "HKDF" || made.name === "PBKDF2" ? null : secretLength(made);
      return supported("deriveBits", algorithm, length);
    }
    case "deriveBits": {
      const length = typeof more === "number" ? more : null;
      if (name === "ECDH" || name === "X25519") {
        const key = algorithm.public;
        if (key === undefined || key.algorithm.name !== name) return false;
        const curve = key.algorithm.namedCurve;
        return length === null || length <= (curve === "P-384" ? 384 : curve === "P-521" ? 528 : 256);
      }
      if (name !== "HKDF" && name !== "PBKDF2") return false;
      hashOf(algorithm);
      given(algorithm.salt, "salt");
      if (name === "HKDF") given(algorithm.info, "info");
      else if (number(algorithm.iterations, "iterations") === 0) return false;
      return length !== null && length % 8 === 0;
    }
    default:
      return false;
  }
}

export class SubtleCrypto {
  constructor(by: Own) {
    if (by !== own) throw new TypeError("Illegal constructor");
  }
  get [Symbol.toStringTag](): string {
    return "SubtleCrypto";
  }

  async digest(algorithm: AlgorithmIdentifier, data: BufferSource): Promise<ArrayBuffer> {
    return buffer(digested(algorithm, _bytesOf(data)));
  }

  generateKey(algorithm: "Ed25519" | "X25519" | { name: "Ed25519" | "X25519" }, extractable: boolean, keyUsages: readonly KeyUsage[]): Promise<CryptoKeyPair>;
  generateKey(algorithm: { name: string; namedCurve: string }, extractable: boolean, keyUsages: readonly KeyUsage[]): Promise<CryptoKeyPair>;
  generateKey(
    algorithm: { name: string; modulusLength: number; publicExponent: Uint8Array; hash: string | { name: string } },
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKeyPair>;
  generateKey(
    algorithm: { name: string; length?: number; hash?: string | { name: string } },
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey>;
  generateKey(algorithm: AlgorithmIdentifier, extractable: boolean, keyUsages: readonly KeyUsage[]): Promise<CryptoKeyPair | CryptoKey>;
  async generateKey(
    asked: AlgorithmIdentifier,
    extractable: boolean,
    usages: readonly KeyUsage[],
  ): Promise<CryptoKeyPair | CryptoKey> {
    const algorithm = normalized(asked);
    const name = algorithm.name;
    if (name === "HKDF" || name === "PBKDF2") throw unsupported(`generating keys of ${name}`);
    const length = secretLength(algorithm);
    if (length !== null) {
      checkedUsages(usages, usagesOf(name, "secret"));
      return secretKey(algorithm, extractable, usages, cut(native.randomBytes(Math.ceil(length / 8)), length));
    }
    const forPrivate = usagesOf(name, "private");
    const forPublic = usagesOf(name, "public");
    const all = checkedUsages(usages, forPrivate.concat(forPublic));
    const forKey = all.filter((usage) => forPrivate.includes(usage));
    if (forKey.length === 0) throw syntax("Key usages empty");
    const out = keyAlgorithm(algorithm);
    let bytes: u8[];
    if (isRsa(name)) {
      const bits = number(algorithm.modulusLength, "modulusLength");
      if (algorithm.publicExponent === undefined) throw new TypeError("the algorithm has no publicExponent");
      const exponent = _bytesOf(algorithm.publicExponent).slice();
      try {
        bytes = await native.generateRsa(bits, exponent);
      } catch (e) {
        throw failed(e.message);
      }
      rsaNumbers(out, bytes, true);
    } else {
      const kind = isEdwards(name) ? name.toLowerCase() : "ec";
      const both = native.generateKeyPairSync(kind, 0, out.namedCurve ?? "", "spki", "der", "pkcs8", "der");
      const n = f64(both[0]) + f64(both[1]) * 256 + f64(both[2]) * 65536;
      bytes = both.slice(4 + n);
    }
    return {
      publicKey: new CryptoKey(own, "public", true, out, all.filter((usage) => forPublic.includes(usage)), publicOf(out, bytes)),
      privateKey: new CryptoKey(own, "private", extractable, out, forKey, bytes),
    };
  }

  importKey(
    format: "jwk",
    keyData: JsonWebKey,
    algorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey>;
  importKey(
    format: Exclude<KeyFormat, "jwk">,
    keyData: BufferSource,
    algorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey>;
  async importKey(
    format: KeyFormat,
    keyData: JsonWebKey | BufferSource,
    algorithm: AlgorithmIdentifier,
    extractable: boolean,
    usages: readonly KeyUsage[],
  ): Promise<CryptoKey> {
    if (keyData instanceof ArrayBuffer || ArrayBuffer.isView(keyData)) {
      return imported(format, _bytesOf(keyData as BufferSource).slice(), algorithm, extractable, usages);
    }
    return imported(format, keyData as JsonWebKey, algorithm, extractable, usages);
  }

  exportKey(format: "jwk", key: CryptoKey): Promise<JsonWebKey>;
  exportKey(format: Exclude<KeyFormat, "jwk">, key: CryptoKey): Promise<ArrayBuffer>;
  async exportKey(format: KeyFormat, key: CryptoKey): Promise<ArrayBuffer | JsonWebKey> {
    const out = exported(format, key);
    return Array.isArray(out) ? buffer(out as u8[]) : (out as JsonWebKey);
  }

  /** The public key of private key `key`. */
  async getPublicKey(key: CryptoKey, keyUsages: readonly KeyUsage[]): Promise<CryptoKey> {
    if (key.type !== "private") throw key.type === "secret" ? unsupported("the public key of a secret one") : access("the key is public");
    const usages = checkedUsages(keyUsages, usagesOf(key.algorithm.name, "public"));
    return new CryptoKey(own, "public", true, key.algorithm, usages, publicOf(key.algorithm, key.__bytes));
  }

  async sign(asked: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer> {
    const algorithm = normalized(asked);
    const name = algorithm.name;
    allow(key, "sign", name);
    const bytes = _bytesOf(data);
    const by = key.__bytes;
    if (name === "HMAC") return buffer(attempt(() => native.hmac(digestName(key.algorithm.hash!.name), by, bytes)));
    const hash = name === "Ed25519" ? "" : digestName(name === "ECDSA" ? hashOf(algorithm) : key.algorithm.hash!.name);
    const pss = name === "RSA-PSS";
    const salt = pss ? number(algorithm.saltLength, "saltLength") : -1;
    return buffer(attempt(() => native.signData(hash, bytes, by, "der", pss ? 6 : 1, salt, "ieee-p1363")));
  }

  async verify(asked: AlgorithmIdentifier, key: CryptoKey, signature: BufferSource, data: BufferSource): Promise<boolean> {
    const algorithm = normalized(asked);
    const name = algorithm.name;
    allow(key, "verify", name);
    const bytes = _bytesOf(data);
    const signed = _bytesOf(signature);
    const by = key.__bytes;
    if (name === "HMAC") {
      const expected = attempt(() => native.hmac(digestName(key.algorithm.hash!.name), by, bytes));
      return expected.length === signed.length && native.timingSafeEqual(expected, signed);
    }
    const hash = name === "Ed25519" ? "" : digestName(name === "ECDSA" ? hashOf(algorithm) : key.algorithm.hash!.name);
    const pss = name === "RSA-PSS";
    const salt = pss ? number(algorithm.saltLength, "saltLength") : -1;
    return attempt(() => native.verifyData(hash, bytes, by, "der", signed, pss ? 6 : 1, salt, "ieee-p1363"));
  }

  async encrypt(asked: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer> {
    const algorithm = normalized(asked);
    allow(key, "encrypt", algorithm.name);
    return buffer(crypt(algorithm, key, _bytesOf(data), true));
  }

  async decrypt(asked: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer> {
    const algorithm = normalized(asked);
    allow(key, "decrypt", algorithm.name);
    return buffer(crypt(algorithm, key, _bytesOf(data), false));
  }

  async deriveBits(asked: AlgorithmIdentifier, baseKey: CryptoKey, length?: number | null): Promise<ArrayBuffer> {
    const algorithm = normalized(asked);
    allow(baseKey, "deriveBits", algorithm.name);
    return buffer(await derive(algorithm, baseKey, length ?? null));
  }

  async deriveKey(
    asked: AlgorithmIdentifier,
    baseKey: CryptoKey,
    derivedKeyAlgorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey> {
    const algorithm = normalized(asked);
    allow(baseKey, "deriveKey", algorithm.name);
    const made = normalized(derivedKeyAlgorithm);
    const length = secretLength(made);
    const agreed = algorithm.name === "ECDH" || algorithm.name === "X25519";
    if (length === null && !agreed) throw unsupported(`deriving a key of ${made.name}`);
    const bytes = await derive(algorithm, baseKey, length);
    return secretKey(made, extractable, keyUsages, bytes);
  }

  async wrapKey(format: KeyFormat, key: CryptoKey, wrappingKey: CryptoKey, asked: AlgorithmIdentifier): Promise<ArrayBuffer> {
    const algorithm = normalized(asked);
    allow(wrappingKey, "wrapKey", algorithm.name);
    const out = exported(format, key);
    if (Array.isArray(out)) return buffer(crypt(algorithm, wrappingKey, out as u8[], true));
    let text = JSON.stringify(out);
    // (AES-KW takes whole blocks: JSON may end in spaces.)
    if (algorithm.name === "AES-KW") while (text.length % 8 !== 0) text += " ";
    return buffer(crypt(algorithm, wrappingKey, Buffer.from(text, "utf8")._raw(), true));
  }

  async unwrapKey(
    format: KeyFormat,
    wrappedKey: BufferSource,
    unwrappingKey: CryptoKey,
    asked: AlgorithmIdentifier,
    unwrappedKeyAlgorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey> {
    const algorithm = normalized(asked);
    allow(unwrappingKey, "unwrapKey", algorithm.name);
    const bytes = crypt(algorithm, unwrappingKey, _bytesOf(wrappedKey), false);
    if (format !== "jwk") return imported(format, bytes, unwrappedKeyAlgorithm, extractable, keyUsages);
    const jwk = attempt(() => JSON.parse(new Buffer(bytes).toString("utf8")) as JsonWebKey, true);
    return imported("jwk", jwk, unwrappedKeyAlgorithm, extractable, keyUsages);
  }

  async encapsulateBits(algorithm: AlgorithmIdentifier, encapsulationKey: CryptoKey): Promise<{ ciphertext: ArrayBuffer; sharedKey: ArrayBuffer }> {
    throw unsupported("key encapsulation");
  }
  async decapsulateBits(algorithm: AlgorithmIdentifier, decapsulationKey: CryptoKey, ciphertext: BufferSource): Promise<ArrayBuffer> {
    throw unsupported("key encapsulation");
  }

  async encapsulateKey(
    algorithm: AlgorithmIdentifier,
    encapsulationKey: CryptoKey,
    sharedKeyAlgorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<{ ciphertext: ArrayBuffer; sharedKey: CryptoKey }> {
    throw unsupported("key encapsulation");
  }
  async decapsulateKey(
    algorithm: AlgorithmIdentifier,
    decapsulationKey: CryptoKey,
    ciphertext: BufferSource,
    sharedKeyAlgorithm: AlgorithmIdentifier,
    extractable: boolean,
    keyUsages: readonly KeyUsage[],
  ): Promise<CryptoKey> {
    throw unsupported("key encapsulation");
  }

  /** Whether `operation` works with `algorithm` and its parameters: with
   * `additional`, a length in bits or the algorithm of the other key. */
  static supports(operation: string, algorithm: AlgorithmIdentifier, additional?: number | null | AlgorithmIdentifier): boolean {
    try {
      return supported(operation, algorithm, additional);
    } catch {
      return false;
    }
  }
}

export const subtle: SubtleCrypto = new SubtleCrypto(own);

/** The class of {@link crypto}. */
export class Crypto {
  readonly subtle: SubtleCrypto = subtle;
  constructor(by: Own) {
    if (by !== own) throw new TypeError("Illegal constructor");
  }
  get [Symbol.toStringTag](): string {
    return "Crypto";
  }
  createHash(algorithm: string): Hash {
    return createHash(algorithm);
  }
  createHmac(algorithm: string, key: BinaryLike | KeyObject): Hmac {
    return createHmac(algorithm, key);
  }
  randomBytes(size: number): Buffer {
    return randomBytes(size);
  }
  randomInt(min: number, max?: number): number {
    return randomInt(min, max);
  }
  randomUUID(): string {
    return randomUUID();
  }
  randomFill<T extends ArrayBufferView>(
    buffer: T,
    offset: number | ((err: Error | null, buf: T) => void),
    size?: number | ((err: Error | null, buf: T) => void),
    callback?: (err: Error | null, buf: T) => void,
  ): void {
    randomFill(buffer, offset, size, callback);
  }
  randomFillSync<T extends ArrayBufferView>(buffer: T, offset?: number, size?: number): T {
    return randomFillSync(buffer, offset, size);
  }
  /** Fills an integer array of at most 65536 bytes. */
  getRandomValues<T extends ArrayBufferView>(array: T): T {
    return getRandomValues(array);
  }
}

/** Web Crypto and the common functions of the module (the global `crypto` of a web page). */
export const crypto: Crypto = new Crypto(own);
/** The same object. */
export const webcrypto: Crypto = crypto;

class Full extends _CryptoModule {
  subtle: SubtleCrypto = subtle;
  crypto: Crypto = crypto;
  webcrypto: Crypto = crypto;
}

export default new Full();
