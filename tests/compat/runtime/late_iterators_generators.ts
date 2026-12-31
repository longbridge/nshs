// Returning from a converted generator, and passing one on.
class G { m(): IterableIterator<number> { const it = [1, 2, 3][Symbol.iterator](); return it; } n(): Iterator<number> { let i = 0; return { next: () => ({ done: false, value: i++ }), return: () => { console.log("ret"); return { done: true, value: undefined }; }, [Symbol.iterator]() { return this; } } as any; } }
type W = { m(): Generator<number>; n(): Generator<number> };
function f(u: unknown) { return u as W; }
const g = f(new G());
for (const x of g.n()) { if (x > 1) break; console.log(x); }
const it = g.m(); it.next(); console.log(it.next().value, [...it]);
const h = () => g.m();
console.log(Array.from(h()).map((x) => x + 1), h()[Symbol.iterator]().next());
function* dbl(it: Iterable<number>) { for (const x of it) yield x * 2; }
console.log([...dbl(g.m())]);
class Holder<T extends { m(): Iterable<number> }> { constructor(private t: T) {} total() { let s = 0; for (const x of this.t.m()) s += x; return s; } }
console.log(new Holder(g).total(), new Holder(new G()).total());
