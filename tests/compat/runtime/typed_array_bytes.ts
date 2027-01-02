// Typed arrays and buffers copied as bytes: overlapping ranges, views at an
// offset, sources of the same and of other element types, and errors.
const show = (name: string, x: unknown): void => console.log(name, JSON.stringify(x));
const list = (x: Iterable<number>): number[] => [...x];
const failure = (f: () => void): string => {
  try {
    f();
    return "none";
  } catch (e) {
    return e instanceof Error ? `${e.name}: ${e.message}` : "?";
  }
};

const u8 = Uint8Array.from([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
const middle = u8.subarray(2, 7);

// `set` with the same element type.
const to = new Uint8Array(8);
to.set(middle, 2);
show("set", list(to));
to.set(new Uint8Array(0), 8);
to.set(middle.subarray(1, 3));
show("set at 0", list(to));
const over = Uint8Array.from([1, 2, 3, 4, 5, 6]);
over.set(over.subarray(0, 4), 2);
show("set forward in itself", list(over));
over.set(over.subarray(2), 0);
show("set backward in itself", list(over));
show("too long", failure(() => to.set(middle, 4)));
show("offset past the end", failure(() => to.set(new Uint8Array(0), 9)));
show("negative offset", failure(() => to.set(middle, -1)));

// With others: converted one by one.
to.set([300, -1, 1.9]);
show("set of an array", list(to));
to.set(new Float64Array([1.5, 257, -2]), 1);
show("set of floats", list(to));
to.set(new Int8Array([-1, -128]), 0);
show("set of int8", list(to));
const clamped = new Uint8ClampedArray(3);
clamped.set(new Int16Array([-5, 300, 20]));
show("clamped", list(clamped));
clamped.set(new Uint8ClampedArray([1, 255]), 1);
show("clamped of its own", list(clamped));

// A copy of an array, or of a part of one.
const copy = new Uint8Array(middle);
copy[0] = 99;
show("copy", [list(copy), list(middle), copy.byteOffset, copy.buffer.byteLength]);
show("from", list(Uint8Array.from(middle)));
show("from another type", list(Uint8Array.from(new Float32Array([1.9, -1]))));
show("mapped", list(Uint8Array.from(middle, (v, k) => v * k)));
show("of another type", list(new Int16Array(new Uint8Array([200, 255]))));
show("empty", [new Uint8Array(new Uint8Array(0)).length, new Float32Array(new Float32Array(0)).byteLength]);

// Wider elements.
const f64 = new Float64Array([1.5, -0, NaN, Infinity, 4]);
const f = new Float64Array(6);
f.set(f64.subarray(1, 4), 2);
console.log("float64", f.join(), Object.is(f[2], -0));
console.log("float64 copy", new Float64Array(f64.subarray(2)).join());
const big = new BigInt64Array([1n, -2n, 3n]);
const more = new BigInt64Array(4);
more.set(big, 1);
console.log("bigint64", more.join(), new BigInt64Array(big).join());
const i32 = new Int32Array([1, 2, 3, 4, 5]);
console.log("copyWithin", i32.copyWithin(1, 0, 3).join(), i32.copyWithin(0, 2).join(), i32.copyWithin(3, 9).join());

// `fill`, `slice` and buffers.
console.log("fill", new Int16Array(7).fill(-2, 1, 6).join(), new Float32Array(3).fill(0.5).join());
console.log("fill many", new Uint16Array(50).fill(513, 3, 45).join(""), new Float64Array(40).fill(-0.5).every((v) => v === -0.5));
console.log("fill none", new Uint8Array(3).fill(7, 2, 1).join(), new Uint8Array(0).fill(1).length);
console.log("fill bigint", new BigUint64Array(3).fill(5n, 1).join());
console.log("slice", u8.slice(3, -2).join(), u8.slice(8, 2).length, i32.slice(-2).join(), middle.slice(1).join());
const part = u8.buffer.slice(2, 5);
new Uint8Array(part)[0] = 0;
show("buffer", [list(new Uint8Array(part)), u8[2], u8.buffer.slice(-3).byteLength, u8.buffer.slice(20).byteLength]);
const zeros = new Uint8Array(100000);
show("zeros", [zeros.length, zeros.every((b) => b === 0)]);
