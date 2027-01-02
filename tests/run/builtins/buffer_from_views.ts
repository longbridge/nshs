// `Buffer.from` copies a typed array, and shares only an `ArrayBuffer`.
import { Buffer } from "buffer";

const bytes = new Uint8Array([1, 2, 3, 4]);
const copy = Buffer.from(bytes);
copy[0] = 9;
copy.fill(7, 1, 3);
console.log(bytes.join(), copy.toString("hex"));
bytes[3] = 5;
console.log(bytes.join(), copy.toString("hex"));

const part = bytes.subarray(1, 3);
const ofPart = Buffer.from(part);
ofPart[0] = 77;
console.log(part.join(), ofPart.toString("hex"), ofPart.length, ofPart.buffer.byteLength >= 2);

const ofBuffer = Buffer.from(copy);
ofBuffer[0] = 1;
console.log(copy[0], ofBuffer[0]);

// Each element is a byte.
console.log(Buffer.from(new Uint16Array([257, 513])).toString("hex"));
console.log(Buffer.from(new Float64Array([1.9, -1, 300, NaN])).toString("hex"));
console.log(Buffer.from(new Int8Array([-1, 5])).toString("hex"));
console.log(Buffer.from(new Uint8Array(0)).length, Buffer.from(new Uint16Array(0)).length);

const shared = Buffer.from(bytes.buffer, 1, 2);
shared[0] = 42;
console.log(bytes.join(), shared.toString("hex"), shared.length);

// (As in Node.js: the rest is for an `ArrayBuffer`, a `DataView` has no elements.)
console.log(Buffer.from(bytes, 1, 2).length, Buffer.from(new DataView(bytes.buffer)).length);
try {
  Buffer.from(new BigInt64Array([1n]));
} catch (e) {
  console.log((e as Error).name);
}
