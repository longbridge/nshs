// Reads done once, constants known when compiling and jumps between blocks:
// what may change between two reads is read again.
const LIMIT = 5;
const RATIO = 0.5;
const ON = true;
const NONE: string | undefined = undefined;
const FLAGS = 3;
console.log(LIMIT * RATIO, ON, NONE, FLAGS & 1);

let level = 1;
class Box {
  value = 1;
  other: Box | null = null;
  label: string | undefined = undefined;
  ratio: number | undefined;
  get twice(): number { return this.value * 2; }
}
function bump(b: Box): void { b.value++; level += 10; }
function again(b: Box, c: Box): string {
  const first = b.value + level;
  c.value = 7;
  const second = b.value + level;
  bump(b);
  const third = b.value + level;
  if (b.value > 3) level = 2;
  return [first, second, third, b.value + level].join();
}
const one = new Box();
console.log(again(one, one), again(new Box(), one), level);

function walk(b: Box | null): number {
  let n = 0;
  while (b !== null) {
    n += b.value;
    if (b.value === 7) { b.value = 1; n += b.value; }
    const next = b.other;
    b.other = null;
    b = next;
    if (b !== null && b.other === null) n += 100;
  }
  return n;
}
const chain = new Box(); chain.other = new Box(); chain.other.value = 7; chain.other.other = new Box();
console.log(walk(chain), walk(chain));

function failing(on: boolean): string {
  const b = new Box();
  try {
    b.value = 3;
    b.label = "set";
    if (on) JSON.parse("{");
    b.value = 4;
    b.label = undefined;
  } catch {
    return `${b.value} ${b.label}`;
  } finally {
    level = LIMIT;
  }
  return `${b.value} ${b.label} ${b.ratio}`;
}
console.log(failing(true), failing(false), level);

// Alike but for the sign, and not a number.
const NAN = NaN;
const MINUS = -0;
console.log(NAN === NAN, 1 / MINUS, Object.is(MINUS, 0), NAN !== NAN, 1 / 0);
const big = 2147483647;
let small = big; small++;
console.log(small, big + 1, (big + 1) | 0, big * big);
function same(x: number): boolean { return x === x; }
console.log(same(1), same(NaN));

// A condition tested again behind a branch, with a change between or not.
function ways(a: string | null | undefined, n: number): string {
  let out = "";
  const some = a !== null && a !== undefined;
  if (some) out += "a"; else out += "b";
  if (some && n > 1) out += "c";
  if (!some || n > 1) { out += "d"; a = n > 2 ? undefined : "x"; }
  if (a === undefined) out += "u"; else if (a === null) out += "n"; else out += a;
  for (let i = 0; i < n; i++) { if (i === 1) continue; if (i > 2) break; out += i; }
  return out;
}
console.log([ways("q", 0), ways("q", 2), ways("q", 5), ways(null, 1), ways(undefined, 3)].join());
let sum = 0;
for (let i = 0; i < 4000; i++) {
  const b = new Box();
  b.other = i % 2 === 0 ? b : null;
  sum += again(b, one).length + ways(i % 3 === 0 ? null : "z", i % 5).length + (b.other === b ? 1 : 0) + b.twice + (b.ratio ?? 1);
}
console.log(sum, level);
