// What newer editions of ECMAScript gave the built-in types, for the programs
// that mention it (`uses_esnext`): most use none of it.

import { toExponential as __number_toExponential } from "native:number";
import { normalize as __string_normalize } from "native:string";

/** The place in an array of `len` elements that `index` names. */
function __arrayPlace(index: number, len: i32, message: string): i32 {
  const n = index !== index ? 0 : Math.trunc(index);
  const at = n < 0 ? len + n : n;
  if (at < 0 || at >= len) {
    throw new RangeError(message);
  }
  return i32(at);
}

/** A copy with `value` at `index` (negative: from the end). */
Array.prototype.with = function <T>(this: readonly T[], index: number, value: T): T[] {
  const at = __arrayPlace(index, this.length, "Invalid index : " + index);
  const out = this.slice();
  out[at] = value;
  return out;
};

/** A copy in reverse order. */
Array.prototype.toReversed = function <T>(this: readonly T[]): T[] {
  return this.slice().reverse();
};

/** A sorted copy (see `sort`). */
Array.prototype.toSorted = function <T>(this: readonly T[], compareFn?: (a: T, b: T) => number): T[] {
  return this.slice().sort(compareFn);
};

/** A copy with `deleteCount` elements from `start` on replaced by `items`. */
Array.prototype.toSpliced = function <T>(
  this: readonly T[],
  start: number = 0,
  deleteCount: number = Infinity,
  ...items: T[]
): T[] {
  const from = __arrayIndex(start, this.length);
  const n = deleteCount !== deleteCount ? 0 : Math.trunc(deleteCount);
  const to = from + Math.min(Math.max(n, 0), this.length - from);
  const out: T[] = [];
  for (let i: i32 = 0; i < from; i++) {
    out.push(this[i]);
  }
  for (const x of items) {
    out.push(x);
  }
  for (let i: i32 = i32(to); i < this.length; i++) {
    out.push(this[i]);
  }
  return out;
};

/** Copies the elements from `start` to before `end` to `target`, in place. */
Array.prototype.copyWithin = function <T>(
  this: T[],
  target: number,
  start: number = 0,
  end: number = Infinity,
): T[] {
  const to = __arrayIndex(target, this.length);
  const part = this.slice(start, end);
  for (let i: i32 = 0; i < part.length && to + i < this.length; i++) {
    this[to + i] = part[i];
  }
  return this;
};

/** The elements of `T` flattened `D` levels deep, as TypeScript has it. */
type __Flat<T, D extends number> = D extends 0 ? T
  : T extends readonly (infer U)[] ? (
    D extends 1 ? U : D extends 2 ? __Flat<U, 1> : D extends 3 ? __Flat<U, 2>
      : D extends 4 ? __Flat<U, 3> : D extends 5 ? __Flat<U, 4> : __Flat<U, D>
  )
  : T;

/** Adds the elements of `xs`, flattened `depth` levels deep, to `out`. */
function __flatInto<T, U>(out: U[], xs: readonly T[], depth: number): void {
  for (const x of xs) {
    if (depth >= 2 && Array.isArray(x)) {
      __flatInto(out, [...x], depth - 1);
    } else if (depth >= 1 && Array.isArray(x)) {
      for (const y of x) {
        out.push(y as unknown as U);
      }
    } else {
      out.push(x as unknown as U);
    }
  }
}

/** The elements, with those of the arrays in it, `depth` levels deep. */
function __arrayFlat<E>(this: readonly (readonly E[])[]): E[];
function __arrayFlat<T>(this: readonly T[]): __Flat<T, 1>[];
function __arrayFlat<T, D extends number>(this: readonly T[], depth: D): __Flat<T, D>[];
function __arrayFlat<T, D extends number = 1>(this: readonly T[], depth: D | undefined): __Flat<T, D>[];
function __arrayFlat<T, D extends number = 1>(this: readonly T[], depth?: D): __Flat<T, D>[] {
  const out: __Flat<T, D>[] = [];
  __flatInto(out, this, depth === undefined ? 1 : depth);
  return out;
}
Array.prototype.flat = __arrayFlat;

namespace Array {
  /** An array of the values of an async or other iterable, or an array-like. */
  export async function fromAsync<T, U = Awaited<T>>(
    src: AsyncIterable<T> | Iterable<T | Promise<T>>,
    f?: (value: Awaited<T>, index: number) => U | Promise<U>,
  ): Promise<Awaited<U>[]> {
    const out: Awaited<U>[] = [];
    let i = 0;
    for await (const x of src) {
      const v = x as Awaited<T>;
      out.push(f === undefined ? (v as unknown as Awaited<U>) : await f(v, i));
      i++;
    }
    return out;
  }
}

/** Whether there are no lone surrogates. */
String.prototype.isWellFormed = function (this: string): boolean {
  const n = this.length;
  for (let i: i32 = 0; i < n; i++) {
    const c = this.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdfff) {
      const next = i + 1 < n ? this.charCodeAt(i + 1) : 0;
      if (c >= 0xdc00 || next < 0xdc00 || next > 0xdfff) {
        return false;
      }
      i++;
    }
  }
  return true;
};

/** The string with U+FFFD for each lone surrogate. */
String.prototype.toWellFormed = function (this: string): string {
  if (this.isWellFormed()) {
    return this;
  }
  let out = "";
  for (const c of this) {
    out += c.isWellFormed() ? c : "\ufffd";
  }
  return out;
};

/** `length` characters from `from` on (negative: from the end). */
String.prototype.substr = function (this: string, from: number, length: number = Infinity): string {
  const n = from !== from ? 0 : Math.trunc(from);
  const start = n < 0 ? Math.max(this.length + n, 0) : n;
  return length > 0 ? this.slice(start, start + length) : "";
};

/** The Unicode normalization form `form` of the string. */
String.prototype.normalize = function (this: string, form: string = "NFC"): string {
  return __string_normalize(this, form);
};

/** The number in exponential notation with `fractionDigits` digits after the
 * point, by default as many as it has. */
Number.prototype.toExponential = function (this: number, fractionDigits?: number): string {
  if (this - this !== 0) {
    return String(this);
  }
  const digits = fractionDigits === undefined ? -1
    : fractionDigits !== fractionDigits ? 0 : Math.trunc(fractionDigits);
  if (fractionDigits !== undefined && (digits < 0 || digits > 100)) {
    throw new RangeError("toExponential() argument must be between 0 and 100");
  }
  return __number_toExponential(this, digits);
};

/** The number with `precision` significant digits. */
Number.prototype.toPrecision = function (this: number, precision?: number): string {
  if (precision === undefined || this - this !== 0) {
    return String(this);
  }
  const p = precision !== precision ? 0 : Math.trunc(precision);
  if (p < 1 || p > 100) {
    throw new RangeError("toPrecision() argument must be between 1 and 100");
  }
  const text = __number_toExponential(this, p - 1);
  const at = text.indexOf("e");
  const e = Number(text.slice(at + 1));
  if (e < -6 || e >= p) {
    return text;
  }
  const sign = text.startsWith("-") ? "-" : "";
  const digits = text.slice(sign.length, at).replaceAll(".", "");
  if (e < 0) {
    return sign + "0." + "0".repeat(-e - 1) + digits;
  }
  const whole = digits.slice(0, e + 1);
  return sign + (e + 1 < p ? whole + "." + digits.slice(e + 1) : whole);
};

namespace Object {
  /** The `items` by the key `keySelector` gives for each. */
  export function groupBy<K extends string | number, T>(
    items: Iterable<T>,
    keySelector: (item: T, index: number) => K,
  ): Partial<Record<K, T[]>> {
    const out: Record<string, T[]> = {};
    let i = 0;
    for (const x of items) {
      const key = String(keySelector(x, i++));
      const group = out[key];
      if (group === undefined) {
        out[key] = [x];
      } else {
        group.push(x);
      }
    }
    return out as unknown as Partial<Record<K, T[]>>;
  }

  /** The names of the own properties of `o`, also of those that are not
   * enumerable (but for those every function or error has, as `name`). */
  export function getOwnPropertyNames<O>(o: O): string[] {
    if (o === null || o === undefined) {
      throw new TypeError("Cannot convert undefined or null to object");
    }
    return o instanceof __Prototype ? __prototypeNames(o) : __ownNames(o, false);
  }

  /** What property `key` of `o` is. */
  export function getOwnPropertyDescriptor<O>(o: O, key: string | number | symbol): PropertyDescriptor | undefined {
    if (o === null || o === undefined) {
      throw new TypeError("Cannot convert undefined or null to object");
    }
    const name = __propertyName(key);
    const are = __attributes(o, name);
    if (are < 0) return undefined;
    const from: any = o;
    if (o instanceof __Prototype) return __prototypeProperty(o, name);
    const functions: any = __objectAccessor(o, name);
    const enumerable = (are & __ENUMERABLE) !== 0;
    const configurable = (are & __CONFIGURABLE) !== 0;
    if (functions === undefined) {
      return { value: from[key], writable: (are & __WRITABLE) !== 0, enumerable, configurable };
    }
    // (`null`: an accessor of an object literal, which is no value.)
    const get: any = functions[0];
    const set: any = functions[1];
    return {
      get: get === null ? (): any => from[key] : get,
      set: set === null
        ? (v: any): void => {
          from[key] = v;
        }
        : set,
      enumerable,
      configurable,
    };
  }

  /** What the own properties of `o` are, by name and by symbol. */
  export function getOwnPropertyDescriptors<O>(o: O): PropertyDescriptorMap {
    const out: PropertyDescriptorMap = {};
    for (const key of getOwnPropertyNames(o)) {
      const of = getOwnPropertyDescriptor(o, key);
      if (of !== undefined) {
        out[key] = of;
      }
    }
    // (By the names of the properties: the program may use no symbols.)
    for (const key of o instanceof __Prototype ? [] : __ownNames(o, true)) {
      const of = getOwnPropertyDescriptor(o, key);
      if (of !== undefined) {
        out[key] = of;
      }
    }
    return out;
  }

  /**
   * An object with prototype `o`: of a class, for its prototype, without its
   * constructor run; an object without one, for `null`, is a new dictionary.
   */
  export function create<O>(o: O, properties?: PropertyDescriptorMap): any {
    const dictionary: Record<string, any> = {};
    const out: any = o === null || o === Object.prototype ? dictionary : __blankOf(o);
    return properties === undefined ? out : Object.defineProperties(out, properties);
  }
}

Object.prototype.propertyIsEnumerable = function (this: unknown, key: string | number | symbol): boolean {
  return __isEnumerable(this, key);
};

/** What a `Set`'s methods take: a set or a map (of its keys). */
interface ReadonlySetLike<T> {
  has(value: T): boolean;
  readonly size: number;
  keys(): Iterator<T>;
}

/** The elements of both sets. */
Set.prototype.union = function <T, U>(this: Set<T>, other: Set<U>): Set<T | U> {
  const out = new Set<T | U>();
  for (const x of this) out.add(x);
  for (const x of other) out.add(x);
  return out;
};

/** The elements `other` has too. */
Set.prototype.intersection = function <T, U>(this: Set<T>, other: Set<U>): Set<T & U> {
  const out = new Set<T & U>();
  for (const x of this) if (__setHas(other, x)) out.add(x as unknown as T & U);
  return out;
};

/** The elements `other` does not have. */
Set.prototype.difference = function <T, U>(this: Set<T>, other: Set<U>): Set<T> {
  const out = new Set<T>();
  for (const x of this) if (!__setHas(other, x)) out.add(x);
  return out;
};

/** The elements only one of both has. */
Set.prototype.symmetricDifference = function <T, U>(this: Set<T>, other: Set<U>): Set<T | U> {
  const out = new Set<T | U>();
  for (const x of this) if (!__setHas(other, x)) out.add(x);
  for (const x of other) if (!__setHas(this, x)) out.add(x);
  return out;
};

/** Whether `other` has every element. */
Set.prototype.isSubsetOf = function <T, U>(this: Set<T>, other: Set<U>): boolean {
  if (this.size > other.size) return false;
  for (const x of this) if (!__setHas(other, x)) return false;
  return true;
};

/** Whether this set has every element of `other`. */
Set.prototype.isSupersetOf = function <T, U>(this: Set<T>, other: Set<U>): boolean {
  if (this.size < other.size) return false;
  for (const x of other) if (!__setHas(this, x)) return false;
  return true;
};

/** Whether no element is in both. */
Set.prototype.isDisjointFrom = function <T, U>(this: Set<T>, other: Set<U>): boolean {
  for (const x of this) if (__setHas(other, x)) return false;
  return true;
};

/** Whether `set` has `x`, a value of another type than its elements'. */
function __setHas<U, X>(set: Set<U>, x: X): boolean {
  return __isType<U>(x) ? set.has(__sameType<U>(x)) : (set as unknown as Set<unknown>).has(x);
}

/** The results of `f` for each value. */
Generator.prototype.map = function* <T, U>(this: Generator<T>, f: (value: T, index: number) => U): Generator<U> {
  let i = 0;
  for (const x of this) yield f(x, i++);
};

/** The values for which `f` is true. */
function __generatorFilter<T, S extends T>(
  this: Generator<T>,
  f: (value: T, index: number) => value is S,
): Generator<S>;
function __generatorFilter<T, R>(this: Generator<T>, f: (value: T, index: number) => R): Generator<T>;
function __generatorFilter<T, S = T, R = boolean>(
  this: Generator<T>,
  f: (value: T, index: number) => R,
): Generator<S> {
  return __filtered<T, S, R>(this, f);
}
function* __filtered<T, S, R>(xs: Generator<T>, f: (value: T, index: number) => R): Generator<S> {
  let i = 0;
  for (const x of xs) if (f(x, i++)) yield x as S;
}
Generator.prototype.filter = __generatorFilter;

/** The first `limit` values. */
Generator.prototype.take = function <T>(this: Generator<T>, limit: number): Generator<T> {
  return __take(this, __limit(limit));
};
function* __take<T>(xs: Generator<T>, limit: number): Generator<T> {
  let left = limit;
  if (left <= 0) {
    xs.return();
    return;
  }
  for (const x of xs) {
    yield x;
    if (--left <= 0) return;
  }
}

/** The values after the first `limit`. */
Generator.prototype.drop = function <T>(this: Generator<T>, limit: number): Generator<T> {
  return __drop(this, __limit(limit));
};
function* __drop<T>(xs: Generator<T>, limit: number): Generator<T> {
  let left = limit;
  for (const x of xs) {
    if (left > 0) left--;
    else yield x;
  }
}

function __limit(limit: number): number {
  if (limit !== limit || Math.trunc(limit) < 0) {
    throw new RangeError(limit + " must be positive");
  }
  return Math.trunc(limit);
}

/** The values of what `f` gives for each value. */
Generator.prototype.flatMap = function* <T, U>(
  this: Generator<T>,
  f: (value: T, index: number) => Iterable<U>,
): Generator<U> {
  let i = 0;
  for (const x of this) yield* f(x, i++);
};

/** `f` applied to what it gave (at first `initialValue`, or the first value)
 * and each value. */
function __generatorReduce<T>(this: Generator<T>, f: (acc: T, value: T, index: number) => T): T;
function __generatorReduce<T, U>(
  this: Generator<T>,
  f: (acc: U, value: T, index: number) => U,
  initialValue: U,
): U;
function __generatorReduce<T, U = T>(
  this: Generator<T>,
  f: (acc: U, value: T, index: number) => U,
  ...initialValue: U[]
): U {
  let i = 0;
  for (const init of initialValue) {
    let acc = init;
    for (const x of this) acc = f(acc, x, i++);
    return acc;
  }
  for (const first of this) {
    let acc = __sameType<U>(first);
    i = 1;
    for (const x of this) acc = f(acc, x, i++);
    return acc;
  }
  throw new TypeError("Reduce of a done iterator with no initial value");
}
Generator.prototype.reduce = __generatorReduce;

/** The values as an array. */
Generator.prototype.toArray = function <T>(this: Generator<T>): T[] {
  const out: T[] = [];
  for (const x of this) out.push(x);
  return out;
};

/** Calls `f` with each value. */
Generator.prototype.forEach = function <T>(this: Generator<T>, f: (value: T, index: number) => void): void {
  let i = 0;
  for (const x of this) f(x, i++);
};

/** Whether `f` is true for a value. */
Generator.prototype.some = function <T, R>(this: Generator<T>, f: (value: T, index: number) => R): boolean {
  let i = 0;
  for (const x of this) if (f(x, i++)) return true;
  return false;
};

/** Whether `f` is true for every value. */
Generator.prototype.every = function <T, R>(this: Generator<T>, f: (value: T, index: number) => R): boolean {
  let i = 0;
  for (const x of this) if (!f(x, i++)) return false;
  return true;
};

/** The first value for which `f` is true. */
function __generatorFind<T, S extends T>(
  this: Generator<T>,
  f: (value: T, index: number) => value is S,
): S | undefined;
function __generatorFind<T, R>(this: Generator<T>, f: (value: T, index: number) => R): T | undefined;
function __generatorFind<T, S = T, R = boolean>(
  this: Generator<T>,
  f: (value: T, index: number) => R,
): S | undefined {
  let i = 0;
  for (const x of this) if (f(x, i++)) return x as S;
  return undefined;
}
Generator.prototype.find = __generatorFind;

/**
 * Calls a function with what was registered for an object once the object
 * has been collected.
 *
 * @template T - What the callback is given.
 */
class FinalizationRegistry<T> {
  private cells: __FinalizationCell<T>[] = [];
  /** What is gone after a collection. */
  private canary: WeakRef<object>;

  /** @param cleanupCallback - Called with what was given to `register`. */
  constructor(private readonly cleanupCallback: (heldValue: T) => void) {
    this.canary = new WeakRef<object>(new __Canary());
    const self = new WeakRef(this);
    const more = __afterJobs;
    __afterJobs = (): boolean => {
      const ran = self.deref()?.run() ?? false;
      return (more !== null && more()) || ran;
    };
  }

  /** `cleanupCallback(heldValue)` once `target` is gone. */
  register(target: object, heldValue: T, unregisterToken?: object): void {
    this.cells.push({
      target: new WeakRef(target),
      held: heldValue,
      token: unregisterToken === undefined ? undefined : new WeakRef(unregisterToken),
    });
  }

  /** Forgets what was registered with `unregisterToken`; whether there was. */
  unregister(unregisterToken: object): boolean {
    const left = this.cells.filter((c) => c.token === undefined || c.token.deref() !== unregisterToken);
    const found = left.length < this.cells.length;
    this.cells = left;
    return found;
  }

  /** Runs the callbacks of the objects that are gone; whether there were. */
  private run(): boolean {
    if (this.cells.length === 0 || this.canary.deref() !== undefined) {
      return false;
    }
    this.canary = new WeakRef<object>(new __Canary());
    const gone = this.cells.filter((c) => c.target.deref() === undefined);
    if (gone.length === 0) {
      return false;
    }
    this.cells = this.cells.filter((c) => !gone.includes(c));
    for (const c of gone) {
      this.cleanupCallback(c.held);
    }
    return true;
  }
}

class __Canary {}

interface __FinalizationCell<T> {
  target: WeakRef<object>;
  held: T;
  token: WeakRef<object> | undefined;
}

/** The string percent-encoded as old scripts did (`%uXXXX`). */
function escape(string: string): string {
  let out = "";
  for (let i: i32 = 0; i < string.length; i++) {
    const c = string.charAt(i);
    const code = string.charCodeAt(i);
    if ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789@*_+-./".includes(c)) {
      out += c;
    } else if (code < 256) {
      out += "%" + code.toString(16).toUpperCase().padStart(2, "0");
    } else {
      out += "%u" + code.toString(16).toUpperCase().padStart(4, "0");
    }
  }
  return out;
}

/** What {@link escape} encoded. */
function unescape(string: string): string {
  let out = "";
  let i = 0;
  while (i < string.length) {
    const wide = string.charAt(i + 1) === "u";
    const from = i + (wide ? 2 : 1);
    const digits = string.charAt(i) === "%" ? string.slice(from, from + (wide ? 4 : 2)) : "";
    let code = digits.length === (wide ? 4 : 2) ? 0 : -1;
    for (const d of digits) {
      const v = "0123456789abcdef".indexOf(d.toLowerCase());
      code = v < 0 || code < 0 ? -1 : code * 16 + v;
    }
    if (code < 0) {
      out += string.charAt(i);
      i++;
    } else {
      out += String.fromCharCode(code);
      i = from + digits.length;
    }
  }
  return out;
}

/** `Iterator()`, where `Iterator` is a value. */
function __builtin_Iterator(): never {
  throw new TypeError("Constructor Iterator requires 'new'");
}

namespace Iterator {
  /** `source` as an iterator with the methods of generators. */
  export function* from<T>(source: Iterable<T>): Generator<T> {
    yield* source;
  }

  /** The values of all `sources`, one after another. */
  export function* concat<T>(...sources: Iterable<T>[]): Generator<T> {
    for (const s of sources) {
      yield* s;
    }
  }
}

/** The value of `key`: `value` unless there is one. */
Map.prototype.getOrInsert = function <K, V>(this: Map<K, V>, key: K, value: V): V {
  if (this.has(key)) {
    return this.get(key)!;
  }
  this.set(key, value);
  return value;
};

/** The value of `key`: what `compute` gives unless there is one. */
Map.prototype.getOrInsertComputed = function <K, V>(this: Map<K, V>, key: K, compute: (key: K) => V): V {
  if (this.has(key)) {
    return this.get(key)!;
  }
  const value = compute(key);
  this.set(key, value);
  return value;
};

/** The value of `key`: `value` unless there is one. */
WeakMap.prototype.getOrInsert = function <K, V>(this: WeakMap<K, V>, key: K, value: V): V {
  if (this.has(key)) {
    return this.get(key)!;
  }
  this.set(key, value);
  return value;
};

/** The value of `key`: what `compute` gives unless there is one. */
WeakMap.prototype.getOrInsertComputed = function <K, V>(this: WeakMap<K, V>, key: K, compute: (key: K) => V): V {
  if (this.has(key)) {
    return this.get(key)!;
  }
  const value = compute(key);
  this.set(key, value);
  return value;
};
