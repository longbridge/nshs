// Iterators of a class used as generators, through closures and lists.
class L { constructor(public n: number) {} next(): IteratorResult<number> { return this.n > 0 ? { value: this.n--, done: false } : { value: undefined, done: true }; } [Symbol.iterator]() { return this; } }
class R { it() { return new L(3); } }
interface I { it(): Generator<number>; }
const u: unknown = new R();
const g = (u as I).it();
console.log([...g], typeof g.next);
console.log(Math.max(...(u as I).it()));
const [p, q] = (u as I).it();
console.log(p, q);
for (const x of (u as I).it()) { if (x === 2) break; console.log(x); }
const list: I[] = [u as I, { *it() { yield 9; } }];
console.log(list.flatMap((l) => [...l.it()]));
const fs = list.map((l) => () => l.it());
console.log(fs.map((f) => Array.from(f(), (x) => x * 2)));
