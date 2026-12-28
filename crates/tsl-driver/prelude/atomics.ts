/**
 * `SharedArrayBuffer` and {@link Atomics}. A program is one thread: no other
 * sees the bytes, and every operation is atomic.
 *
 * @module
 */

/** A buffer other threads could share; views read and write it as others. */
class SharedArrayBuffer extends ArrayBuffer {
  /** Whether the length can grow: never. */
  get growable(): boolean {
    return false;
  }

  slice(begin?: number, end?: number): SharedArrayBuffer {
    const part = super.slice(begin, end);
    const out = new SharedArrayBuffer(0);
    out.__bytes = part.__bytes;
    return out;
  }

  transfer(_newByteLength?: number): ArrayBuffer {
    throw new TypeError("SharedArrayBuffer cannot be transferred");
  }
}

type __AtomicNumbers =
  | Int8Array
  | Uint8Array
  | Int16Array
  | Uint16Array
  | Int32Array
  | Uint32Array;

/** The position `index` of an array of `length` elements. */
function __atomicIndex(length: number, index: number): number {
  const i = Math.trunc(index) || 0;
  if (i < 0 || i >= length) {
    throw new RangeError("Invalid atomic access index");
  }
  return i;
}

/** Writes `value` and returns what was there. */
function __atomicSwap(array: __AtomicNumbers, index: number, value: number): number {
  const i = __atomicIndex(array.length, index);
  const old = array.at(i) ?? 0;
  array.fill(value, i, i + 1);
  return old;
}

/** Operations on the elements of integer typed arrays. */
namespace Atomics {
  /** Adds `value`; returns the old one, as the others do. */
  export function add(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, load(array, index) + value);
  }
  export function and(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, load(array, index) & value);
  }
  export function or(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, load(array, index) | value);
  }
  export function xor(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, load(array, index) ^ value);
  }
  export function sub(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, load(array, index) - value);
  }
  export function exchange(array: __AtomicNumbers, index: number, value: number): number {
    return __atomicSwap(array, index, value);
  }
  /** Writes `value` where `expected` is. */
  export function compareExchange(
    array: __AtomicNumbers,
    index: number,
    expected: number,
    value: number,
  ): number {
    const old = load(array, index);
    const wanted = array.slice(0, 1).fill(expected).at(0);
    return old === wanted ? __atomicSwap(array, index, value) : old;
  }
  export function load(array: __AtomicNumbers, index: number): number {
    return array.at(__atomicIndex(array.length, index)) ?? 0;
  }
  export function store(array: __AtomicNumbers, index: number, value: number): number {
    const v = Math.trunc(value) || 0;
    __atomicSwap(array, index, v);
    return v;
  }
  /** Whether operations on elements of `size` bytes take no lock. */
  export function isLockFree(size: number): boolean {
    return size === 1 || size === 2 || size === 4 || size === 8;
  }
  /** Wakes those waiting at `index`: there are none. */
  export function notify(array: Int32Array, index: number, _count?: number): number {
    __atomicIndex(array.length, index);
    return 0;
  }
  /** Not allowed: it would wait for ever. */
  export function wait(
    _array: Int32Array,
    _index: number,
    _value: number,
    _timeout?: number,
  ): "ok" | "not-equal" | "timed-out" {
    throw new TypeError("Atomics.wait cannot be called in this context");
  }
  export function pause(_iterations?: number): void {}
}
