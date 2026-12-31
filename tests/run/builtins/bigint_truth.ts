// `0n` is false.
const z = 0n,
  o = 5n;
let v: bigint = 0n;
const a: any = 0n;
const u: bigint | undefined = JSON.parse("1") ? 0n : undefined;
const m: number | bigint = JSON.parse("1") ? 0n : 1;
console.log(
  0n ? 1 : 2,
  z ? 1 : 2,
  v ? 1 : 2,
  a ? 1 : 2,
  u ? 1 : 2,
  m ? 1 : 2,
  o ? 1 : 2,
  !v,
  !!z,
  v || "d",
  v && "x",
  Boolean(v),
  Boolean(a),
  [0n, 1n].filter(Boolean).length,
  [0n, 1n].filter((x) => x).length,
);
if (v) console.log("bad");
while (v) {
  break;
}
v ||= 3n;
console.log(v);
v &&= 0n;
console.log(v, z ?? 1);
for (let i = 3n; i; i--) console.log(i);
do {
  v--;
} while (v < -5n && v);
console.log(v, z === 0n, -0n ? 1 : 2);
const h = (x: bigint | null) => (x ? "t" : "f");
console.log(h(0n), h(1n), h(null));
console.log(["" ? 1 : 2, NaN ? 1 : 2, -0 ? 1 : 2, "0" ? 1 : 2]);
