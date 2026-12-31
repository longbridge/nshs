/**
 * WHATWG- and Node.js-compatible URL parsing, manipulation, and query parameter utilities.
 *
 * Provides {@link URL} and {@link URLSearchParams}, along with IDNA domain conversion
 * ({@link domainToASCII}, {@link domainToUnicode}) and `file://` path helpers
 * ({@link fileURLToPath}, {@link pathToFileURL}).
 *
 * @example
 * ```ts
 * import { URL, URLSearchParams } from "url";
 *
 * const url = new URL("/search?q=nshs", "https://example.com");
 * url.searchParams.append("page", "1");
 * console.log(url.href); // "https://example.com/search?q=nshs&page=1"
 * ```
 *
 * @module
 */
import * as _core from "native:core";

function encodeFormComponent(str: string): string {
  const bytes = _core.strToBytes(str, "utf8");
  const hex = "0123456789ABCDEF";
  let out = "";
  for (let i: i32 = 0; i < bytes.length; i++) {
    const b = f64(bytes[i]);
    if (b === 0x20) {
      out += "+";
    } else if (
      (b >= 0x41 && b <= 0x5a) ||
      (b >= 0x61 && b <= 0x7a) ||
      (b >= 0x30 && b <= 0x39) ||
      b === 0x2a ||
      b === 0x2d ||
      b === 0x2e ||
      b === 0x5f
    ) {
      out += String.fromCharCode(b);
    } else {
      out += "%" + hex[i32(Math.trunc(b / 16))] + hex[i32(b % 16)];
    }
  }
  return out;
}

function hexDigit(ch: number): number {
  if (ch >= 48 && ch <= 57) return ch - 48;
  if (ch >= 65 && ch <= 70) return ch - 55;
  if (ch >= 97 && ch <= 102) return ch - 87;
  return -1;
}

function decodeFormComponent(str: string): string {
  const bytes: u8[] = [];
  let i = 0;
  while (i < str.length) {
    const ch = str.charCodeAt(i);
    if (ch === 43) {
      bytes.push(u8(32));
      i++;
    } else if (ch === 37 && i + 2 < str.length) {
      const hi = hexDigit(str.charCodeAt(i + 1));
      const lo = hexDigit(str.charCodeAt(i + 2));
      if (hi >= 0 && lo >= 0) {
        bytes.push(u8(hi * 16 + lo));
        i += 3;
        continue;
      }
      bytes.push(u8(37));
      i++;
    } else {
      const sub = _core.strToBytes(str[i], "utf8");
      for (let j: i32 = 0; j < sub.length; j++) {
        bytes.push(sub[j]);
      }
      i++;
    }
  }
  return _core.bytesToStr(bytes, "utf8");
}

/**
 * Mutable collection of URL query string key-value pairs (`application/x-www-form-urlencoded`).
 *
 * Preserves insertion order and supports duplicate keys. When accessed via
 * {@link URL.searchParams}, mutations automatically keep the parent URL's `search`
 * string synchronized.
 *
 * @example
 * ```ts
 * const params = new URLSearchParams("a=1&b=2");
 * params.append("a", "3");
 * params.toString(); // "a=1&b=2&a=3"
 * ```
 */
export class URLSearchParams {
  _pairs: [string, string][];
  _onChange: (() => void) | null;

  /**
   * Creates a new `URLSearchParams` instance.
   *
   * Accepts four initializer forms:
   * - `string`: query string (with or without a leading `?`), decoded as `application/x-www-form-urlencoded` (`+` becomes space).
   * - `Iterable<[string, string]>`: `[name, value]` pairs (an array, a `Map`), preserving order and duplicates.
   * - `Record<string, string>`: plain object whose own enumerable keys become parameters.
   * - `URLSearchParams`: creates a shallow copy of another instance's pairs.
   *
   * Omit `init` to create an empty collection.
   *
   * @param init - Optional initial query string, tuple array, record, or `URLSearchParams` to copy.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const fromStr = new URLSearchParams("?q=hello+world&tag=a&tag=b");
   * const fromObj = new URLSearchParams({ page: "1", limit: "20" });
   * const fromPairs = new URLSearchParams([["k", "1"], ["k", "2"]]);
   * ```
   */
  constructor(
    init?: string | Iterable<[string, string]> | Record<string, string> | URLSearchParams
  ) {
    this._pairs = [];
    this._onChange = null;
    if (init === undefined) return;
    if (typeof init === "string") {
      this._parse(init);
    } else if (init instanceof URLSearchParams) {
      for (let i = 0; i < init._pairs.length; i++) {
        this._pairs.push([init._pairs[i][0], init._pairs[i][1]]);
      }
    } else {
      const given: any = init;
      if (typeof given[Symbol.iterator] === "function") {
        for (const item of given) {
          const pair: any[] = [...item];
          if (pair.length !== 2) {
            throw new TypeError("Each query pair must be an iterable [name, value] tuple");
          }
          this._pairs.push([String(pair[0]), String(pair[1])]);
        }
      } else {
        for (const k of Object.keys(given)) this._pairs.push([k, String(given[k])]);
      }
    }
  }

  /** @internal */
  _parse(query: string): void {
    this._pairs = [];
    let s = query;
    if (s.startsWith("?")) s = s.slice(1);
    if (s.length === 0) return;
    const parts = s.split("&");
    for (let i = 0; i < parts.length; i++) {
      const part = parts[i];
      if (part.length === 0) continue;
      const eq = part.indexOf("=");
      if (eq === -1) {
        this._pairs.push([decodeFormComponent(part), ""]);
      } else {
        this._pairs.push([
          decodeFormComponent(part.slice(0, eq)),
          decodeFormComponent(part.slice(eq + 1)),
        ]);
      }
    }
  }

  private _notify(): void {
    if (this._onChange !== null) {
      this._onChange();
    }
  }

  /** Total number of query parameter entries (including duplicate keys). */
  get size(): number {
    return f64(this._pairs.length);
  }

  /**
   * Appends a new `[name, value]` pair to the end of the query list without
   * overwriting existing entries with the same `name`.
   *
   * When attached to a {@link URL}, automatically updates `url.search`.
   *
   * @param name - Parameter name.
   * @param value - Parameter value.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("tag=ts");
   * params.append("tag", "wasm");
   * params.toString(); // "tag=ts&tag=wasm"
   * ```
   */
  append(name: string, value: string): void {
    this._pairs.push([name, value]);
    this._notify();
  }

  /**
   * Deletes all entries matching `name`, or only those matching both `name`
   * and `value` when `value` is provided.
   *
   * When attached to a {@link URL}, automatically updates `url.search`.
   *
   * @param name - Parameter name to remove.
   * @param value - Optional value filter; when given, only pairs with both matching name and value are removed.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("tag=a&tag=b&tag=c");
   * params.delete("tag", "b"); // removes only tag=b
   * params.toString();         // "tag=a&tag=c"
   * params.delete("tag");      // removes all remaining "tag" entries
   * params.toString();         // ""
   * ```
   */
  delete(name: string, value?: string): void {
    const next: [string, string][] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      const p = this._pairs[i];
      const matchName = p[0] === name;
      const matchVal = value === undefined || p[1] === value;
      if (!(matchName && matchVal)) {
        next.push(p);
      }
    }
    this._pairs = next;
    this._notify();
  }

  /**
   * Returns the first value associated with `name`, or `null` if no entry
   * with that name exists.
   *
   * Use {@link URLSearchParams.getAll} when a key may appear more than once.
   *
   * @param name - Parameter name to look up.
   * @returns The first matching value, or `null`.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("a=1&a=2");
   * params.get("a"); // "1"
   * params.get("b"); // null
   * ```
   */
  get(name: string): string | null {
    for (let i = 0; i < this._pairs.length; i++) {
      if (this._pairs[i][0] === name) {
        return this._pairs[i][1];
      }
    }
    return null;
  }

  /**
   * Returns all values associated with `name` in insertion order.
   *
   * @param name - Parameter name to look up.
   * @returns An array of matching values (empty if none exist).
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("color=red&size=m&color=blue");
   * params.getAll("color"); // ["red", "blue"]
   * params.getAll("other"); // []
   * ```
   */
  getAll(name: string): string[] {
    const out: string[] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      if (this._pairs[i][0] === name) {
        out.push(this._pairs[i][1]);
      }
    }
    return out;
  }

  /**
   * Checks whether an entry with `name` exists, or whether an exact
   * `[name, value]` pair exists when `value` is specified.
   *
   * @param name - Parameter name to check.
   * @param value - Optional value that must also match.
   * @returns `true` if a matching entry exists; otherwise `false`.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("role=admin&role=editor");
   * params.has("role");           // true
   * params.has("role", "editor"); // true
   * params.has("role", "guest");  // false
   * ```
   */
  has(name: string, value?: string): boolean {
    for (let i = 0; i < this._pairs.length; i++) {
      if (this._pairs[i][0] === name) {
        if (value === undefined || this._pairs[i][1] === value) {
          return true;
        }
      }
    }
    return false;
  }

  /**
   * Sets the value associated with `name` to `value`, removing any duplicate
   * entries for `name`.
   *
   * If `name` already exists, the first occurrence is updated in place and all
   * subsequent occurrences are discarded; otherwise a new pair is appended.
   * When attached to a {@link URL}, automatically updates `url.search`.
   *
   * @param name - Parameter name.
   * @param value - Parameter value.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("a=1&b=2&a=3");
   * params.set("a", "9");
   * params.toString(); // "a=9&b=2"
   * ```
   */
  set(name: string, value: string): void {
    let found = false;
    const next: [string, string][] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      const p = this._pairs[i];
      if (p[0] === name) {
        if (!found) {
          next.push([name, value]);
          found = true;
        }
      } else {
        next.push(p);
      }
    }
    if (!found) {
      next.push([name, value]);
    }
    this._pairs = next;
    this._notify();
  }

  /**
   * Sorts all key-value pairs in place using a stable sort by parameter name
   * (UTF-16 code unit order per the WHATWG URL specification).
   *
   * Entries sharing the same parameter name preserve their relative order.
   * When attached to a {@link URL}, automatically updates `url.search`.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("b=2&a=first&c=3&a=second");
   * params.sort();
   * params.toString(); // "a=first&a=second&b=2&c=3"
   * ```
   */
  sort(): void {
    // Stable sort by UTF-16 code units of key (WHATWG spec).
    const n = this._pairs.length;
    for (let i = 1; i < n; i++) {
      const cur = this._pairs[i];
      let j = i - 1;
      while (j >= 0 && this._pairs[j][0] > cur[0]) {
        this._pairs[j + 1] = this._pairs[j];
        j--;
      }
      this._pairs[j + 1] = cur;
    }
    this._notify();
  }

  /**
   * Returns all parameter names in insertion order.
   *
   * @returns An iterator of the parameter names.
   */
  keys(): IterableIterator<string> {
    const out: string[] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      out.push(this._pairs[i][0]);
    }
    return out.values();
  }

  /**
   * Returns all parameter values in insertion order.
   *
   * @returns An iterator of the parameter values.
   */
  values(): IterableIterator<string> {
    const out: string[] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      out.push(this._pairs[i][1]);
    }
    return out.values();
  }

  /**
   * Returns all `[name, value]` pairs in insertion order (including
   * duplicate keys), as they are now.
   *
   * @returns An iterator of `[name, value]` tuples.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("x=1&y=2");
   * for (const [k, v] of params.entries()) {
   *   console.log(k, v);
   * }
   * ```
   */
  entries(): IterableIterator<[string, string]> {
    const out: [string, string][] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      out.push([this._pairs[i][0], this._pairs[i][1]]);
    }
    return out.values();
  }

  /** {@link entries}: `for (const [name, value] of params)`. */
  [Symbol.iterator](): IterableIterator<[string, string]> {
    return this.entries();
  }

  /**
   * Invokes `cb` once for each entry in insertion order with `(value, key, parent)`.
   *
   * Note that `value` is passed as the first argument and `key` as the second,
   * matching `Map.prototype.forEach` and the WHATWG specification.
   *
   * @param cb - Callback executed for each query parameter.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams("a=1&b=2");
   * params.forEach((value, key) => {
   *   console.log(`${key}=${value}`);
   * });
   * ```
   */
  forEach(
    cb: (value: string, key: string, parent: URLSearchParams) => void,
    thisArg?: unknown
  ): void {
    for (let i = 0; i < this._pairs.length; i++) {
      cb(this._pairs[i][1], this._pairs[i][0], this);
    }
  }

  /**
   * Serializes the query parameters to an `application/x-www-form-urlencoded`
   * string without a leading `?`.
   *
   * Spaces are encoded as `+` and non-unreserved UTF-8 bytes are
   * uppercase percent-encoded (`%XX`).
   *
   * @returns The serialized query string, or `""` when empty.
   *
   * @example
   * ```ts
   * import { URLSearchParams } from "url";
   *
   * const params = new URLSearchParams({ q: "hello world", lang: "en" });
   * params.toString(); // "q=hello+world&lang=en"
   * ```
   */
  toString(): string {
    const out: string[] = [];
    for (let i = 0; i < this._pairs.length; i++) {
      out.push(
        `${encodeFormComponent(this._pairs[i][0])}=${encodeFormComponent(this._pairs[i][1])}`
      );
    }
    return out.join("&");
  }

  get [Symbol.toStringTag](): string {
    return "URLSearchParams";
  }
}

/**
 * WHATWG-compatible parsed URL representation with live component getters and setters.
 *
 * Supports parsing absolute URLs as well as resolving relative URLs against a base URL.
 *
 * @example
 * ```ts
 * const u = new URL("https://example.com:8080/api/v1?debug=1#top");
 * u.hostname; // "example.com"
 * u.port;     // "8080"
 * u.pathname; // "/api/v1"
 * ```
 */
export class URL {
  _protocol: string = "";
  _username: string = "";
  _password: string = "";
  _hostname: string = "";
  _port: string = "";
  _pathname: string = "";
  _search: string = "";
  _hash: string = "";
  _hasAuthority: boolean = false;
  _searchParams: URLSearchParams;
  /** Live {@link URLSearchParams} view synchronized with this URL's query string. */
  get searchParams(): URLSearchParams {
    return this._searchParams;
  }

  /**
   * Parses `input` as a URL, optionally resolving it against `base`.
   *
   * Leading and trailing whitespace is trimmed from `input`. When `input` is a
   * relative URL, `base` must be a valid absolute URL string or {@link URL}
   * instance. Default ports for special schemes (`80` for `http:`/`ws:`, `443`
   * for `https:`/`wss:`, `21` for `ftp:`) are normalized to `""`, and
   * {@link URL.searchParams} is kept synchronized with `search`.
   *
   * @param input - Absolute or relative URL string.
   * @param base - Optional base URL string or `URL` instance used when `input` is relative.
   * @throws {TypeError} If `input` (or `base`) cannot be parsed as a valid URL.
   *
   * @example
   * ```ts
   * import { URL } from "url";
   *
   * const abs = new URL("https://example.com:443/a/../b?x=1#top");
   * abs.href; // "https://example.com/b?x=1#top"
   *
   * const rel = new URL("../items?page=2", "https://example.com/api/v1/users");
   * rel.href; // "https://example.com/api/items?page=2"
   * ```
   */
  constructor(input: string | URL, base?: string | URL) {
    this._searchParams = new URLSearchParams();
    this._searchParams._onChange = () => {
      const q = this._searchParams.toString();
      this._search = q.length > 0 ? `?${q}` : "";
    };
    this._parseUrl(typeof input === "string" ? input : input.href, base);
    this._searchParams._parse(this._search);
  }

  /** The host's `createObjectURL` and `revokeObjectURL`, where it has blobs. */
  static _objectUrls: { create: (blob: any) => string; revoke: (url: string) => void } | null = null;

  /** A `blob:` URL of `blob`, until it is revoked (where the host has blobs). */
  static createObjectURL(blob: object): string {
    const host = URL._objectUrls;
    if (host === null) throw new TypeError("this host has no blob URLs");
    return host.create(blob);
  }

  /** Ends the use of a `blob:` URL. */
  static revokeObjectURL(url: string): void {
    URL._objectUrls?.revoke(url);
  }

  /**
   * Returns `true` if `input` (optionally resolved against `base`) can be
   * parsed as a valid URL without throwing.
   *
   * @param input - URL string to validate.
   * @param base - Optional base URL string or `URL` instance.
   * @returns `true` if parsing succeeds; otherwise `false`.
   *
   * @example
   * ```ts
   * import { URL } from "url";
   *
   * URL.canParse("https://example.com");        // true
   * URL.canParse("/docs", "https://example.com"); // true
   * URL.canParse("not a url");                   // false
   * ```
   */
  static canParse(input: string | URL, base?: string | URL): boolean {
    try {
      new URL(input, base);
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Parses `input` (optionally resolved against `base`) into a {@link URL},
   * returning `null` instead of throwing a {@link TypeError} on invalid input.
   *
   * @param input - URL string to parse.
   * @param base - Optional base URL string or `URL` instance.
   * @returns The parsed {@link URL}, or `null` if invalid.
   *
   * @example
   * ```ts
   * import { URL } from "url";
   *
   * const ok = URL.parse("/status", "https://api.example.com");
   * const bad = URL.parse("://invalid"); // null
   * ```
   */
  static parse(input: string | URL, base?: string | URL): URL | null {
    try {
      return new URL(input, base);
    } catch {
      return null;
    }
  }

  private _parseUrl(rawInput: string, base?: string | URL): void {
    const baseStr =
      base === undefined ? "" : base instanceof URL ? base.href : base;
    this._take(_core.parseUrl(rawInput.trim(), baseStr));
  }

  /** Takes the parts of a parsed URL (`native:core`'s `parseUrl`). */
  private _take(parts: string[]): void {
    this._protocol = parts[0];
    this._username = parts[1];
    this._password = parts[2];
    this._hostname = parts[3];
    this._port = parts[4];
    this._pathname = parts[5];
    this._search = parts[6];
    this._hash = parts[7];
    this._hasAuthority = parts[8] === "1";
  }

  /** Sets property `name` as its WHATWG setter does. */
  private _set(name: string, value: string): void {
    this._take(_core.setUrl(this.href, name, value));
  }

  /**
   * Scheme portion of the URL including the trailing colon (e.g. `"https:"`).
   *
   * Setting `protocol` lowercases the value, appends `:` if omitted, and clears
   * {@link URL.port} if it matches the new scheme's default port.
   */
  get protocol(): string {
    return this._protocol;
  }
  set protocol(v: string) {
    this._set("protocol", v);
  }

  /** Username component of the URL authority, or `""` if none is present. */
  get username(): string {
    return this._username;
  }
  set username(v: string) {
    this._set("username", v);
  }

  /** Password component of the URL authority, or `""` if none is present. */
  get password(): string {
    return this._password;
  }
  set password(v: string) {
    this._set("password", v);
  }

  /** Lowercased host name without port (e.g. `"example.com"` or `"[::1]"`). */
  get hostname(): string {
    return this._hostname;
  }
  set hostname(v: string) {
    this._set("hostname", v);
  }

  /**
   * Explicit port number as a decimal string (`"0"`–`"65535"`), or `""` when
   * using the protocol's default port.
   *
   * Setting `port` ignores invalid values and those out of range
   * (`0`–`65535`), and normalizes the scheme's default port to `""`.
   */
  get port(): string {
    return this._port;
  }
  set port(v: string) {
    this._set("port", v);
  }

  /** Host name combined with `:port` when an explicit port is set. */
  get host(): string {
    return this._port !== ""
      ? `${this._hostname}:${this._port}`
      : this._hostname;
  }
  set host(v: string) {
    this._set("host", v);
  }

  /**
   * Read-only serialized origin of the URL (`"protocol//host"` for HTTP/WS/FTP schemes,
   * or `"null"` for opaque origins).
   */
  get origin(): string {
    if (
      this._protocol === "http:" ||
      this._protocol === "https:" ||
      this._protocol === "ws:" ||
      this._protocol === "wss:" ||
      this._protocol === "ftp:"
    ) {
      return `${this._protocol}//${this.host}`;
    }
    return "null";
  }

  /** Path component of the URL (normalized for special schemes). */
  get pathname(): string {
    return this._pathname;
  }
  set pathname(v: string) {
    this._set("pathname", v);
  }

  /**
   * Query string including a leading `?`, or `""` when empty.
   *
   * Setting `search` prepends `?` if omitted, treats `""` and `"?"` as empty,
   * and re-parses {@link URL.searchParams} to stay synchronized.
   */
  get search(): string {
    // (`?` alone is in the `href` only; so is `#`.)
    return this._search === "?" ? "" : this._search;
  }
  set search(v: string) {
    this._set("search", v);
    this._searchParams._parse(this._search);
  }

  /**
   * Fragment identifier including a leading `#`, or `""` when empty.
   *
   * Setting `hash` prepends `#` if omitted and treats `""` and `"#"` as empty.
   */
  get hash(): string {
    return this._hash === "#" ? "" : this._hash;
  }
  set hash(v: string) {
    this._set("hash", v);
  }

  /**
   * Complete serialized URL string.
   *
   * Setting `href` re-parses the entire URL and updates all components
   * (including {@link URL.searchParams}), throwing a {@link TypeError} if the
   * assigned string is not a valid absolute URL.
   */
  get href(): string {
    let out = this._protocol;
    if (this._hasAuthority) {
      out += "//";
      if (this._username !== "" || this._password !== "") {
        out += this._username;
        if (this._password !== "") {
          out += `:${this._password}`;
        }
        out += "@";
      }
      out += this.host;
    }
    out += this._pathname;
    out += this._search;
    out += this._hash;
    return out;
  }
  set href(v: string) {
    this._parseUrl(v);
    this._searchParams._parse(this._search);
  }

  /**
   * Returns the serialized URL string (equivalent to {@link href}).
   *
   * @returns The full URL string.
   */
  toString(): string {
    return this.href;
  }

  /**
   * Returns the serialized URL string for `JSON.stringify` (equivalent to {@link href}).
   *
   * @returns The full URL string.
   */
  toJSON(): string {
    return this.href;
  }

  get [Symbol.toStringTag](): string {
    return "URL";
  }
}

/**
 * Converts an internationalized Unicode domain name to its ASCII (Punycode /
 * IDNA) representation.
 *
 * Returns `""` if `domain` is not a valid domain name.
 *
 * @param domain - Unicode domain name to convert.
 * @returns The ASCII representation of `domain`, or `""` if invalid.
 *
 * @example
 * ```ts
 * import { domainToASCII } from "url";
 *
 * domainToASCII("español.com"); // "xn--espaol-zwa.com"
 * domainToASCII("example.com"); // "example.com"
 * ```
 */
export function domainToASCII(domain: string): string {
  return _core.domainToAscii(domain);
}

/**
 * Converts an ASCII (Punycode / IDNA) domain name back to its Unicode
 * representation.
 *
 * Returns `""` if `domain` is not a valid domain name.
 *
 * @param domain - ASCII domain name to convert.
 * @returns The Unicode representation of `domain`, or `""` if invalid.
 *
 * @example
 * ```ts
 * import { domainToUnicode } from "url";
 *
 * domainToUnicode("xn--espaol-zwa.com"); // "español.com"
 * ```
 */
export function domainToUnicode(domain: string): string {
  return _core.domainToUnicode(domain);
}

/**
 * Converts a `file://` URL string or {@link URL} instance into a
 * platform-specific local filesystem path, properly percent-decoding encoded
 * path segments (such as `%20` for spaces).
 *
 * @param url - File URL string or `URL` object with a `file:` protocol.
 * @returns The resolved local filesystem path.
 * @throws {TypeError} If `url` is not a valid `file:` URL.
 *
 * @example
 * ```ts
 * import { URL, fileURLToPath } from "url";
 *
 * const p1 = fileURLToPath("file:///tmp/my%20file.txt");
 * const p2 = fileURLToPath(new URL("file:///tmp/data.json"));
 * ```
 */
export function fileURLToPath(url: string | URL): string {
  const s = url instanceof URL ? url.href : url;
  return _core.fileUrlToPath(s);
}

/**
 * Converts a local filesystem path into a properly percent-encoded `file://`
 * {@link URL} instance.
 *
 * Spaces and special URL characters (such as `#`, `?`, `%`) in `filepath` are
 * percent-encoded so they are preserved safely in the resulting URL pathname.
 *
 * @param filepath - Local filesystem path (absolute or relative).
 * @returns A `URL` with `protocol === "file:"` representing the path.
 *
 * @example
 * ```ts
 * import { pathToFileURL } from "url";
 *
 * const fileUrl = pathToFileURL("/tmp/hello world.txt");
 * console.log(fileUrl.href); // "file:///tmp/hello%20world.txt"
 * ```
 */
export function pathToFileURL(filepath: string): URL {
  return new URL(_core.pathToFileUrl(filepath));
}

/**
 * Resolves a target URL `to` relative to a base URL `from` (equivalent to
 * `new URL(to, from).href`).
 *
 * @param from - Absolute base URL string.
 * @param to - Target (relative or absolute) URL string.
 * @returns The resolved absolute URL string.
 * @throws {TypeError} If `from` is not a valid base URL or resolution fails.
 *
 * @example
 * ```ts
 * import { resolve } from "url";
 *
 * resolve("https://example.com/one/two", "three");  // "https://example.com/one/three"
 * resolve("https://example.com/one/two", "/root");  // "https://example.com/root"
 * ```
 */
export function resolve(from: string, to: string): string {
  return new URL(to, from).href;
}

/** What {@link format} writes of a URL (all of it by default). */
export interface URLFormatOptions {
  /** The user name and password. */
  auth?: boolean;
  /** The part after `#`. */
  fragment?: boolean;
  /** The query. */
  search?: boolean;
  /** The host in Unicode, not as Punycode (`false` by default). */
  unicode?: boolean;
}

/**
 * Serializes a URL, without the parts `options` leave out.
 *
 * @param urlObject - The URL to serialize.
 * @param options - What to write of it.
 * @returns The serialized URL string.
 *
 * @example
 * ```ts
 * import { URL, format } from "url";
 *
 * const u = new URL("https://user@example.com/docs?v=1#top");
 * format(u); // "https://user@example.com/docs?v=1#top"
 * format(u, { auth: false, fragment: false, search: false }); // "https://example.com/docs"
 * ```
 */
export function format(urlObject: URL | string, options?: URLFormatOptions): string {
  const url = typeof urlObject === "string" ? new URL(urlObject) : urlObject;
  let auth = "";
  if (options?.auth !== false && url.username !== "") {
    auth = url.password === "" ? `${url.username}@` : `${url.username}:${url.password}@`;
  }
  const host = options?.unicode === true ? unicodeHost(url) : url.host;
  const search = options?.search === false ? "" : url.search;
  const hash = options?.fragment === false ? "" : url.hash;
  const slashes = url._hasAuthority ? "//" : "";
  return url.protocol + slashes + auth + host + url.pathname + search + hash;
}

function unicodeHost(url: URL): string {
  const name = _core.domainToUnicode(url.hostname);
  return url.port === "" ? name : `${name}:${url.port}`;
}

/** The options `http.request` takes for a URL. */
export interface HttpOptions {
  protocol: string;
  hostname: string;
  hash?: string;
  search?: string;
  pathname: string;
  /** The path with the query. */
  path: string;
  href: string;
  /** `user:password` */
  auth?: string;
  port?: string;
}

/**
 * The parts of `url` as the options of an HTTP request.
 *
 * @example
 * ```ts
 * import { URL, urlToHttpOptions } from "url";
 *
 * urlToHttpOptions(new URL("https://a:b@example.com/x?y=1")).path; // "/x?y=1"
 * ```
 */
export function urlToHttpOptions(url: URL): HttpOptions {
  const { protocol, hostname, hash, search, pathname, href, port } = url;
  return {
    protocol,
    hostname,
    ...(hash === "" ? {} : { hash: hash.slice(1) }),
    ...(search === "" ? {} : { search }),
    pathname,
    path: pathname + search,
    href,
    ...(url.username === "" ? {} : { auth: `${url.username}:${url.password}` }),
    ...(port === "" ? {} : { port }),
  };
}

/** Default export exposing {@link URL}, {@link URLSearchParams}, and URL helper functions. */
export default {
  URL,
  URLSearchParams,
  domainToASCII,
  domainToUnicode,
  fileURLToPath,
  pathToFileURL,
  resolve,
  format,
  urlToHttpOptions,
};
