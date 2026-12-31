/**
 * Built-in {@link JSON} utility for parsing and serializing JSON text.
 *
 * `JSON.parse<T>` parses directly into `T` (inferred from the expected context
 * type when omitted; the type must be known). `JSON.stringify`
 * supports custom `toJSON(key)` methods, replacer functions or property
 * allow-lists, and indentation formatting.
 *
 * @remarks
 * `JSON.stringify` detects circular object graphs and throws a
 * {@link TypeError}. Objects defining a `toJSON(key)` method (such as
 * {@link Date}) have that method invoked before serialization or replacer
 * evaluation.
 *
 * @example
 * ```ts
 * const data = JSON.parse<{ name: string; count: number }>('{"name":"demo","count":3}');
 * const text = JSON.stringify(data, null, 2);
 * console.log(text);
 * ```
 *
 * @module
 */

import {
  getField as __reflectGet,
  lengthOf as __reflectLength,
  callMethod1 as __reflectCall1,
  fieldNames as __reflectKeys,
  hasField as __reflectHas,
} from "reflect";
declare module "native:json" {
  /** Parses `text` into a value of the type described by `type` (from
   * `typeOf<T>()`): a `SyntaxError` for invalid JSON, a `TypeError` for a
   * value of another type or a type that cannot be parsed into. */
  export function parse<T>(text: string, type: i32): T;
}
declare module "native:reflect" {
  /** The index of the description of `T` in the program's type table. */
  export function typeOf<T>(): i32;
}
import { stringify as __jsonStringify, parse as __jsonParse } from "native:json";
import { typeOf as __typeOf } from "native:reflect";

/** The length of an array seen as `unknown`. */
function __jsonLength(a: unknown): number {
  const n = __reflectLength(a);
  return typeof n === "number" ? n : 0;
}

/** What `reviver` makes of property `key` of `holder`, its own first. */
function __jsonRevive(holder: any, key: string, reviver: (key: string, value: any) => any): any {
  const value = holder[key];
  if (value !== null && typeof value === "object") {
    for (const k of __reflectKeys(value)) {
      const made = __jsonRevive(value, k, reviver);
      if (made === undefined) {
        delete value[k];
      } else {
        value[k] = made;
      }
    }
  }
  return reviver(key, value);
}

/** Whether `val` is an object (not an array) or a function with a `toJSON` method. */
function __jsonHasToJson(val: unknown): boolean {
  if (val === null || (typeof val !== "object" && typeof val !== "function") || Array.isArray(val)) {
    return false;
  }
  return __reflectHas(val, "toJSON");
}

/** `val.toJSON(key)` when `val` has such a method, else `val`. */
function __jsonCallToJson(key: string, val: unknown): unknown {
  if (__jsonHasToJson(val)) {
    return __reflectCall1(val, "toJSON", key);
  }
  return val;
}

function __jsonCheckCycle(cur: unknown, stack: unknown[]): void {
  for (const s of stack) {
    if (s === cur) {
      throw new TypeError("Converting circular structure to JSON");
    }
  }
}

/** Primitive `val` as JSON text. */
function __jsonPrimitive(val: boolean | number | string): string {
  return String(__jsonStringify(val, undefined, null));
}

/**
 * Serializes `val` (the property `key` of its holder) as JSON text, applying
 * `toJSON(key)` methods and the replacer (ECMAScript `SerializeJSONProperty`);
 * `undefined` when the value is not serializable (functions, `undefined`).
 */
function __jsonWrite(
  key: string,
  val: unknown,
  replacer: ((key: string, value: unknown) => unknown) | null,
  allow: string[] | null,
  gap: string,
  indent: string,
  stack: unknown[],
): string | undefined {
  let cur = __jsonCallToJson(key, val);
  if (replacer !== null) {
    cur = replacer(key, cur);
  }
  if (cur === null) {
    return "null";
  }
  if (typeof cur === "boolean" || typeof cur === "number" || typeof cur === "string") {
    return __jsonPrimitive(cur);
  }
  if (typeof cur === "bigint") {
    throw new TypeError("Do not know how to serialize a BigInt");
  }
  if (typeof cur !== "object") {
    return undefined;
  }
  __jsonCheckCycle(cur, stack);
  stack.push(cur);
  const inner = indent + gap;
  const parts: string[] = [];
  let out: string;
  if (Array.isArray(cur)) {
    const n = __jsonLength(cur);
    for (let i = 0; i < n; i++) {
      const v = __jsonWrite("" + i, __reflectGet(cur, i), replacer, allow, gap, inner, stack);
      parts.push(v === undefined ? "null" : v);
    }
    if (parts.length === 0) {
      out = "[]";
    } else if (gap === "") {
      out = "[" + parts.join(",") + "]";
    } else {
      out = "[\n" + inner + parts.join(",\n" + inner) + "\n" + indent + "]";
    }
  } else {
    // (Properties read as the program reads them: a getter is called.)
    const from: any = cur;
    const names = allow !== null ? allow : __reflectKeys(cur);
    for (const k of names) {
      if (allow !== null && !__reflectHas(cur, k)) {
        continue;
      }
      const v = __jsonWrite(k, from[k], replacer, allow, gap, inner, stack);
      if (v !== undefined) {
        parts.push(__jsonPrimitive(k) + (gap === "" ? ":" : ": ") + v);
      }
    }
    if (parts.length === 0) {
      out = "{}";
    } else if (gap === "") {
      out = "{" + parts.join(",") + "}";
    } else {
      out = "{\n" + inner + parts.join(",\n" + inner) + "\n" + indent + "}";
    }
  }
  stack.pop();
  return out;
}

/** The indentation unit of `JSON.stringify`'s `space` argument. */
function __jsonGap(space: number | string | undefined): string {
  if (typeof space === "number") {
    const n = Math.min(10, Math.floor(space));
    return n >= 1 ? " ".repeat(n) : "";
  }
  if (typeof space === "string") {
    return space.slice(0, 10);
  }
  return "";
}

/**
 * Built-in namespace providing methods for parsing JSON strings and serializing
 * values to JSON text.
 */
class JSON {
  static readonly [Symbol.toStringTag] = "JSON";

  /**
   * Parses a JSON string and constructs the value described by the text.
   *
   * @remarks
   * When a type argument `T` is supplied (or inferred from an assignment target
   * or return type), nshs parses directly into `T`; what is not of that type
   * is read at run time, as without one.
   *
   * Without a type argument or a context to infer it from, `T` is `any` (as
   * TypeScript's result): the value read at run time.
   *
   * @template T - Target type to parse into (explicit, or inferred from context; `any` otherwise).
   * @param text - Valid JSON string to parse.
   * @param reviver - Called with each property (the innermost first) and its value: what it returns is the value.
   * @returns The parsed value typed as `T`.
   * @throws {SyntaxError} If `text` is not valid JSON.
   *
   * @example
   * Parsing JSON into a strongly typed object:
   * ```ts
   * interface Config {
   *   host: string;
   *   port: number;
   * }
   * const cfg = JSON.parse<Config>('{"host":"localhost","port":8080}');
   * console.log(cfg.host, cfg.port);
   * ```
   *
   */
  static parse<T = any>(text: string, reviver?: ((key: string, value: any) => any) | null): T {
    if (typeof reviver === "function") {
      return __jsonRevive({ "": __jsonParse<any>(text, __typeOf<any>()) }, "", reviver) as T;
    }
    try {
      return __jsonParse<T>(text, __typeOf<T>());
    } catch (e) {
      if (!(e instanceof TypeError)) throw e;
      // (Not of the type as it is declared: what it is, if it can be a `T`.)
      const value = __jsonParse<any>(text, __typeOf<any>());
      try {
        return value as T;
      } catch {
        throw e;
      }
    }
  }
  /**
   * Converts a value to a JSON string, optionally replacing values or filtering
   * object properties and inserting whitespace for readability.
   *
   * Objects implementing a `toJSON(key)` method (such as {@link Date}) are
   * transformed via `toJSON(key)` before serialization.
   *
   * @remarks
   * - **Function replacer**: Called top-down starting with `("", value)`. For
   *   each object property, returning `undefined` omits the property from the
   *   output.
   * - **Array replacer**: Acts as an allow-list of property names to include
   *   when serializing objects (arrays are unaffected).
   * - **Indentation (`space`)**: A positive number indents each nesting level by
   *   that many spaces; a non-empty string indents using that string (for
   *   example `"\t"`). Passing `0`, `""`, or omitting `space` produces compact
   *   single-line JSON.
   * - **Circular references**: Encountering an object that is already an
   *   ancestor in the current traversal stack throws a {@link TypeError}.
   *
   * @template T - Type of the value being serialized.
   * @param value - The value to convert to a JSON string.
   * @param replacer - Optional function `(key, value) => unknown` that transforms results, or an array of property names to include.
   * @param space - Optional number of spaces (or indentation string) used for pretty-printing.
   * @returns JSON-formatted string representation of `value`.
   * @throws {TypeError} If a circular object reference is encountered.
   *
   * @example
   * Pretty-printing with indentation and filtering keys with an allow-list:
   * ```ts
   * const user = { id: 1, name: "Ada", password: "secret" };
   * console.log(JSON.stringify(user, ["id", "name"], 2));
   * ```
   *
   * @example
   * Transforming values with a replacer function:
   * ```ts
   * const payload = { amount: 10, internal: true };
   * const text = JSON.stringify(
   *   payload,
   *   (key: string, val: unknown): unknown => {
   *     if (key === "internal") return undefined;
   *     if (typeof val === "number") return val * 100;
   *     return val;
   *   },
   *   "\t",
   * );
   * console.log(text);
   * ```
   */
  // Generic so that an object literal argument keeps its own type.
  static stringify<T>(
    value: T,
    replacer?: ((key: string, value: unknown) => unknown) | string[] | null,
    space?: number | string,
  ): string {
    const allow = Array.isArray(replacer) ? replacer : null;
    const call = typeof replacer === "function" ? replacer : null;
    let text: unknown = null;
    if (call === null) {
      // (`null` when code of the program is to run: a `toJSON` method or a
      // getter.)
      text = __jsonStringify(value, space, allow);
    }
    if (text === null) {
      text = __jsonWrite("", value, call, allow, __jsonGap(space), "", []);
    }
    // (Nothing to write, `undefined` or a function: `undefined`, as in
    // JavaScript, though typed `string` as in TypeScript.)
    if (typeof text !== "string") {
      let missing!: string;
      return missing;
    }
    return text;
  }
}

/** `JSON.stringify` as a value. */
function __stringifyValue(value: any, replacer?: any, space?: any): string {
  return JSON.stringify(value, replacer, space);
}

/** `JSON.parse` as a value. */
function __parseValue(text: string, reviver?: any): any {
  return JSON.parse(text, reviver);
}
