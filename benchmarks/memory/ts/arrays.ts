// Large dense numeric arrays (~40 MB raw data: 4M int32 + 2M float64 + 8M uint8).
const ints = new Int32Array(4000000);
for (let i: number = 0; i < ints.length; i++) {
  ints[i] = i & 1023;
}
const floats = new Float64Array(2000000);
for (let i: number = 0; i < floats.length; i++) {
  floats[i] = (i & 255) * 0.5;
}
const bytes = new Uint8Array(8000000);
for (let i: number = 0; i < bytes.length; i++) {
  bytes[i] = i & 255;
}

let sum: number = 0;
for (let i: number = 0; i < ints.length; i++) {
  sum += ints[i];
}
for (let i: number = 0; i < floats.length; i++) {
  sum += Math.trunc(floats[i]);
}
for (let i: number = 0; i < bytes.length; i++) {
  sum += bytes[i];
}
print(`${sum}`);
