// Operations on random `bigint`s, and their conversions.
let sd = 12345;
const rn = () => {
  sd = (sd * 48271) % 2147483647;
  return sd / 2147483647;
};
const ri = (n: number) => Math.floor(rn() * n);
function big(): bigint {
  let s = String(1 + ri(9));
  const n = ri(45);
  for (let i = 0; i < n; i++) s += ri(10);
  if (ri(8) === 0) s = "0";
  if (ri(6) === 0) s = String(2n ** BigInt(ri(130)) + BigInt(ri(3) - 1));
  const b = BigInt(s);
  return ri(2) ? b : -b;
}
const t = (f: () => unknown) => {
  try {
    return String(f());
  } catch (e) {
    return (e as Error).name;
  }
};
for (let i = 0; i < 150; i++) {
  const a = big(),
    b = big(),
    k = BigInt(ri(140) - 20),
    n = (rn() - 0.5) * 10 ** ri(25),
    r = 2 + ri(35);
  console.log(
    [
      t(() => a + b),
      t(() => a - b),
      t(() => a * b),
      t(() => a / b),
      t(() => a % b),
      t(() => a & b),
      t(() => a | b),
      t(() => a ^ b),
      t(() => ~a),
      t(() => a << k),
      t(() => a >> k),
      t(() => a ** BigInt(ri(6) - 1)),
      a < b,
      a >= b,
      a == b,
      a < n,
      a > n,
      a == (n as any),
      Number(a) + 1,
      a.toString(r),
      BigInt.asIntN(ri(100), a),
      BigInt.asUintN(ri(100), a),
      t(() => BigInt(Math.trunc(n))),
      t(() => BigInt(n)),
      a.toLocaleString("en-US"),
      parseInt(String(a)),
      BigInt("0x" + (a < 0n ? -a : a).toString(16)),
    ].join(" "),
  );
}
console.log(
  BigInt(" 12 "),
  BigInt(""),
  t(() => BigInt("1.5")),
  t(() => BigInt("1n")),
  t(() => BigInt("-0x1")),
  BigInt("0b101"),
  BigInt("0o17"),
  BigInt(true),
  typeof 1n,
  1n + "a",
  `${2n}`,
  JSON.stringify({ a: String(1n) }),
  t(() => JSON.stringify({ a: 1n })),
  [3n, 1n, 2n].sort().join(),
  [3n, 1n, 2n].sort((a, b) => (a < b ? -1 : 1)).join(),
  new Set([1n, 1n, 2n]).size,
  new Map([[1n, "x"]]).get(1n),
  [1n, 2n].includes(2n),
  [1n, 2n].indexOf(2n),
  Object.is(1n, 1n),
  0n === -0n,
  Number.isInteger(1n as any),
  isNaN(Number(1n)),
  Math.max(Number(3n), 2),
  5n > 4,
  "5" == (5n as any),
  10n ** 30n,
);
let x = 5n;
x += 2n;
x *= 3n;
x -= 1n;
x /= 4n;
x %= 3n;
x <<= 70n;
x >>= 3n;
x **= 2n;
x |= 1n;
x &= 0xffffffffffffffffffffffn;
x ^= 5n;
console.log(x, x++, ++x, -x);
switch (x > 0n ? 3n : 4n) {
  case 3n:
    console.log("three");
    break;
  case 4n:
    console.log("four");
}
for (const b of [
  -99980382039659228571428571n,
  99980382039659224571428571n,
  2n ** 64n + 1025n,
  2n ** 1024n - 2n ** 970n,
  2n ** 1024n,
  (1n << 53n) + 1n,
  (1n << 53n) + 3n,
  (1n << 54n) + 2n,
  (1n << 54n) + 6n,
  9007199254740993n * 1024n,
  12345678901234567890123456789012345678901234567890n,
])
  console.log(Number(b), Number(-b), parseFloat(b.toString()));
