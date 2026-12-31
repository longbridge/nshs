// `parseInt` of more digits than a number has, and `BigInt` of such numbers.
let sd = 99;
const rn = () => {
  sd = (sd * 48271) % 2147483647;
  return sd / 2147483647;
};
const ri = (n: number) => Math.floor(rn() * n);
for (let i = 0; i < 60; i++)
  for (const r of [2, 4, 8, 10, 16, 32]) {
    let s = "";
    const n = 1 + ri(80);
    for (let j = 0; j < n; j++) s += ri(r).toString(r);
    const v = parseInt(s, r);
    console.log(r, v, r === 10 ? Number(s) : 0);
  }
console.log(
  parseInt("9007199254740993"),
  parseInt("100000000000000000000001"),
  parseInt("0x20000000000003"),
  parseInt("0x200000000000011"),
  parseInt("1" + "0".repeat(400)),
  parseInt("f".repeat(400), 16),
  parseInt(""),
  parseInt("12px"),
  parseInt("z", 36),
  parseInt("-0"),
  parseInt("+5"),
  parseInt("  7"),
  parseInt("1e3"),
  parseInt("12", 37),
  parseInt("11", 1),
  BigInt(1e24),
  BigInt(2 ** 1023),
  BigInt(-1e300) === BigInt("-" + BigInt(1e300)),
  BigInt(9007199254740992),
  10n ** 24n < 1e24,
  BigInt(Number.MAX_VALUE),
);
