// `-0`: a map keeps it as `0`, and people's languages write its sign.
console.log(
  new Map([[-0, "a"]]),
  new Set([-0, 0]),
  new Map<any, number>([
    [-0, 1],
    ["x", 2],
  ]),
  [...new Set([1, -0])].map((x) => 1 / x),
  new Set<string | number>([-0, "0"]),
  new Set([1n, 0n]),
  new Map<unknown, number>([[-0, 1]]),
);
const big = new Map<number, number>();
for (let i = 20; i >= -20; i--) big.set(i * -1 * 0.5, i);
console.log(
  [...big.keys()].filter((k) => Object.is(k, -0)).length,
  big.get(0),
  big.get(-0),
  big.has(-0),
);
console.log(
  (-0).toLocaleString(),
  (-0.2).toLocaleString("en-US", { maximumFractionDigits: 0 }),
  new Intl.NumberFormat("en-US").format(-0),
);
const f = (x: number | bigint) => Object.is(x, -0);
const g = (x: number) => Object.is(x, -0);
const h = (x: unknown) => Object.is(x, -0);
const i = (x: any) => 1 / x;
const j = (x: number | string | undefined) => Object.is(x, -0);
const z = -0;
const k: number | bigint = -0;
let v: any = -0;
console.log(
  f(-0),
  g(-0),
  h(-0),
  i(-0),
  j(-0),
  f(z),
  h(z),
  Object.is(k, -0),
  Object.is(v, -0),
);
let n = 0;
const m = -n;
console.log(
  f(m),
  h(m),
  Object.is(m, -0),
  Object.is(-n, -0),
  [m, -0, 0 * -1],
  Math.round(-0.2),
  n * -5,
  Object.is(n * -5, -0),
  0 % -1,
  -4 % 2,
  Object.is(-4 % 2, -0),
);
const o: { a: number | null; b: unknown } = { a: -0, b: -0 };
console.log(
  o,
  Object.is(o.a, -0),
  new Map<unknown, number>([[-0, 1]]),
  new Set([-0]),
);
console.log(
  Math.min(0, -0),
  Math.max(-0, 0),
  Math.sign(-0),
  Math.trunc(-0.5),
  -0 + 0,
  -0 - 0,
  Math.abs(-0),
  Math.ceil(-0.5),
  parseInt("-0"),
  parseFloat("-0"),
  Number("-0"),
  +"-0",
  JSON.parse("-0"),
);
const xs = [3, -3];
for (const x of xs)
  console.log(x * 0, (x | 0) * 0, Math.floor(x) * 0, x % 3, -(x - x));
let c = 0;
for (let q = 0; q < 2; q++) {
  c = q * -1;
  console.log(c, 1 / c);
}
