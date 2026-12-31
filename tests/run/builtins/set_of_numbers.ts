// Numbers as keys: put in by the interpreter and looked up by native code.
const odd = [0, -0, NaN, -NaN, 0 / 0, Infinity, -Infinity, 1.5, -1.5, 5e-324, 1e308, 2 ** 31, 2 ** 53, -1, 0.1 + 0.2, 0.3];
const first = new Set<number>(odd);
const names = new Map<number, string>();
for (const x of odd) names.set(x, String(x));
function has(s: Set<number>, x: number): boolean {
  return s.has(x);
}
let found = 0;
for (let i = 0; i < 20000; i++) {
  const x = odd[i % odd.length];
  if (has(first, x) && names.get(x) === String(x)) found++;
  if (has(first, i + 7.25)) found = -1;
}
console.log(found, first.size, names.size, [...first].map((x) => Object.is(x, -0)).filter(Boolean).length);
const many = new Set<number>();
for (let i = 0; i < 30000; i++) many.add(((i * 7919) % 10007) - 5000);
let sum = 0;
for (let x = -6000; x < 6000; x++) if (many.has(x)) sum += x;
for (const x of many) if (x % 2 === 0) many.delete(x);
console.log(many.size, sum, many.has(NaN), many.has(-5), many.has(4));
const small = new Set<number | string>([1, "1", 2]);
console.log(small.has(1), small.has("1"), small.has(3));
// An object that only the looking code has, among others as keys.
class Box {
  k = 0;
  constructor(
    public v: number[],
    public name: string,
  ) {}
}
const boxes = new Set<Box>();
for (let i = 0; i < 20; i++) boxes.add(new Box([i], "b"));
function look(i: number): Box {
  const b = new Box([i, i + 1], "n" + i);
  b.k = boxes.has(b) ? 1 : 2;
  return b;
}
const all: Box[] = [];
for (let i = 0; i < 300; i++) all.push(look(i), new Box([1000, 2000], "x"));
console.log(all.reduce((n, b) => n + b.v[1] + b.k + b.name.length, 0));
