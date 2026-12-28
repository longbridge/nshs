// The base64 and hexadecimal text of bytes (`Uint8Array.prototype.toBase64`,
// ...), for the programs that mention it (`uses_base64`).

/** How bytes are written in base64: the `alphabet` (`"base64"` unless given),
 * and whether the `=` at the end are left out. */
interface __ToBase64Options {
  alphabet?: "base64" | "base64url";
  omitPadding?: boolean;
}

/** How base64 is read: the `alphabet`, and what the last characters may be
 * when they are not a multiple of four. */
interface __FromBase64Options {
  alphabet?: "base64" | "base64url";
  lastChunkHandling?: "loose" | "strict" | "stop-before-partial";
}

/** How much `setFromBase64` and `setFromHex` read and wrote. */
interface __SetFromResult {
  read: number;
  written: number;
}

const __BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/** The bytes in base64. */
Uint8Array.prototype.toBase64 = function (this: Uint8Array, options?: __ToBase64Options): string {
  const letters = __BASE64 + (options?.alphabet === "base64url" ? "-_" : "+/");
  const pad = options?.omitPadding !== true;
  const len = this.length;
  let out = "";
  for (let i = 0; i < len; i += 3) {
    const b0 = this[i];
    const b1 = i + 1 < len ? this[i + 1] : 0;
    const b2 = i + 2 < len ? this[i + 2] : 0;
    out += letters.charAt(b0 >> 2) + letters.charAt(((b0 & 3) << 4) | (b1 >> 4));
    if (i + 1 < len) {
      out += letters.charAt(((b1 & 15) << 2) | (b2 >> 6));
    } else if (pad) {
      out += "=";
    }
    if (i + 2 < len) {
      out += letters.charAt(b2 & 63);
    } else if (pad) {
      out += "=";
    }
  }
  return out;
};

/** The bytes as two hexadecimal digits each. */
Uint8Array.prototype.toHex = function (this: Uint8Array): string {
  const digits = "0123456789abcdef";
  let out = "";
  for (let i = 0; i < this.length; i++) {
    out += digits.charAt(this[i] >> 4) + digits.charAt(this[i] & 15);
  }
  return out;
};

/** What the character with code `c` stands for in base64, or -1. */
function __base64Digit(c: number, url: boolean): number {
  if (c >= 65 && c <= 90) return c - 65;
  if (c >= 97 && c <= 122) return c - 71;
  if (c >= 48 && c <= 57) return c + 4;
  if (c === (url ? 45 : 43)) return 62;
  if (c === (url ? 95 : 47)) return 63;
  return -1;
}

/** The bytes base64 `text` stands for, at most `max`, and how many of its
 * characters they are. */
function __readBase64(text: string, options: __FromBase64Options | undefined, max: number): { bytes: number[]; read: number } {
  const url = options?.alphabet === "base64url";
  const last = options?.lastChunkHandling ?? "loose";
  const bytes: number[] = [];
  let read = 0;
  let bits = 0;
  let count = 0;
  let i = 0;
  const bad = (): SyntaxError => new SyntaxError("The base64 text is not correctly encoded");
  const space = (c: number): boolean => c === 32 || c === 9 || c === 10 || c === 12 || c === 13;
  while (i < text.length && bytes.length < max) {
    const c = text.charCodeAt(i);
    if (space(c)) {
      i++;
      continue;
    }
    if (c === 61) {
      if (count < 2) throw bad();
      i++;
      if (count === 2) {
        while (i < text.length && space(text.charCodeAt(i))) i++;
        if (i >= text.length) {
          if (last === "stop-before-partial") return { bytes, read };
          throw bad();
        }
        if (text.charCodeAt(i) !== 61) throw bad();
        i++;
      }
      while (i < text.length && space(text.charCodeAt(i))) i++;
      if (i < text.length || (last === "strict" && (bits & (count === 2 ? 15 : 3)) !== 0)) throw bad();
      if (bytes.length + count - 1 > max) return { bytes, read };
      bytes.push((count === 2 ? bits >> 4 : bits >> 10) & 255);
      if (count === 3) bytes.push((bits >> 2) & 255);
      return { bytes, read: text.length };
    }
    const digit = __base64Digit(c, url);
    if (digit < 0) throw bad();
    // (A group that does not fit is left.)
    if (count >= 1 && bytes.length + count > max) return { bytes, read };
    bits = (bits << 6) | digit;
    count++;
    i++;
    if (count === 4) {
      bytes.push((bits >> 16) & 255, (bits >> 8) & 255, bits & 255);
      bits = 0;
      count = 0;
      read = i;
    }
  }
  if (count === 0) return { bytes, read: bytes.length < max ? text.length : read };
  if (last === "stop-before-partial") return { bytes, read };
  if (last === "strict" || count === 1) throw bad();
  bytes.push((count === 2 ? bits >> 4 : bits >> 10) & 255);
  if (count === 3) bytes.push((bits >> 2) & 255);
  return { bytes, read: text.length };
}

/** The bytes hexadecimal `text` stands for, at most `max`. */
function __readHex(text: string, max: number): number[] {
  if (text.length % 2 !== 0) {
    throw new SyntaxError("The hexadecimal text must have an even number of digits");
  }
  const bytes: number[] = [];
  const digit = (c: number): number => {
    if (c >= 48 && c <= 57) return c - 48;
    const lower = c | 32;
    if (lower >= 97 && lower <= 102) return lower - 87;
    throw new SyntaxError("The text has characters that are not hexadecimal digits");
  };
  for (let i = 0; i < text.length && bytes.length < max; i += 2) {
    bytes.push(digit(text.charCodeAt(i)) * 16 + digit(text.charCodeAt(i + 1)));
  }
  return bytes;
}

namespace Uint8Array {
  /** The bytes that base64 `text` stands for. */
  export function fromBase64(text: string, options?: __FromBase64Options): Uint8Array {
    return new Uint8Array(__readBase64(text, options, Infinity).bytes);
  }

  /** The bytes that hexadecimal `text` stands for. */
  export function fromHex(text: string): Uint8Array {
    return new Uint8Array(__readHex(text, Infinity));
  }
}

/** Writes the bytes that base64 `text` stands for from the start on. */
Uint8Array.prototype.setFromBase64 = function (
  this: Uint8Array,
  text: string,
  options?: __FromBase64Options,
): __SetFromResult {
  const { bytes, read } = __readBase64(text, options, this.length);
  this.set(bytes);
  return { read, written: bytes.length };
};

/** Writes the bytes that hexadecimal `text` stands for from the start on. */
Uint8Array.prototype.setFromHex = function (this: Uint8Array, text: string): __SetFromResult {
  const bytes = __readHex(text, this.length);
  this.set(bytes);
  return { read: bytes.length * 2, written: bytes.length };
};
