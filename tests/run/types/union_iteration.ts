function g(xs: string[] | Set<number> | string): string { let n = ""; for (const x of xs) n += x; return n; }
console.log(g(["1", "2"]), g(new Set([3])), g("ab"));
function h<T>(xs: readonly T[] | Map<string, T>): number { let n = 0; for (const x of xs) n++; return n; }
console.log(h([1]), h(new Map([["a", 1], ["b", 2]])));
function* gen() { try { yield 1; yield 2; } finally { console.log("closed"); } }
function k(xs: number[] | Generator<number>): number { for (const x of xs) { if (x === 1) return 7; } return 0; }
console.log(k(gen()), k([2]));
async function m(xs: (number | Promise<number>)[] | AsyncIterable<string>) { for await (const x of xs) { const y: number | string = x; console.log(y); } }
await m([1, Promise.resolve(2)]);
async function* ag() { yield "q"; }
await m(ag());
function sp(xs: number[] | Set<number>): number[] { return [...xs, 0]; }
console.log(sp([1]), sp(new Set([2])));
console.log(Array.from(new Set([1]) as number[] | Set<number>));
type X = number[] | Set<number>;
const x: X = new Set([1]) as X;
console.log(new Set(x).size, new Map(([["a", 1]] as [string, number][] | Map<string, number>)).size);
const [p] = x; console.log(p);
const a = new Set([4]) as any;
for (const q of a) console.log(q);
console.log([...a], Array.from(a), new Set(a as Iterable<number>).size);
const mm = new Map([["a", 1]]);
console.log(new Set(mm.keys()).size, new Set(new Set([1])).size, new Map(mm).size, new Set("aab").size);
const it2: Iterable<number> = new Set([1]); console.log(new Set(it2).size);
