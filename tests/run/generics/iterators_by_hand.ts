// `Iterable` and `AsyncIterable` of iterators written by hand, whose `return()` a loop left early calls.
export {};
class B implements Iterable<number> {
  [Symbol.iterator](): Iterator<number> {
    let i = 0;
    return {
      next: (): IteratorResult<number> => (i < 2 ? { value: i++, done: false } : { value: undefined, done: true }),
      return: (): IteratorResult<number> => { console.log("retB"); return { value: undefined, done: true }; },
    };
  }
}
const xs: Iterable<number> = new B();
for (const x of xs) { console.log(x); break; }
console.log([...xs], Array.from(xs), new Set(xs).size, Math.max(...xs));
const lit: Iterable<string> = { [Symbol.iterator]() { let n = 0; return { next() { return n++ < 2 ? { value: "v" + n, done: false } : { value: undefined, done: true }; } }; } };
console.log([...lit]);
class N { i = 0; next(): IteratorResult<string> { return this.i++ < 2 ? { value: "n" + this.i, done: false } : { value: undefined, done: true }; } }
class C { [Symbol.iterator](): N { return new N(); } }
const [a, ...rest] = new C();
console.log(a, rest, [...(new C() as Iterable<string>)]);
class D implements AsyncIterable<string> { [Symbol.asyncIterator](): AsyncIterator<string> { let n = 0; return { async next() { return n++ < 2 ? { value: "d" + n, done: false } : { value: undefined, done: true }; }, async return() { console.log("retD"); return { value: undefined, done: true }; } }; } }
async function all<T>(it: AsyncIterable<T>): Promise<T[]> { const out: T[] = []; for await (const x of it) out.push(x); return out; }
console.log(await all(new D()));
const d: AsyncIterable<string> = new D();
for await (const x of d) { console.log(x); break; }
{
const it: AsyncIterable<number> = {
  [Symbol.asyncIterator]() {
    let i = 0;
    const own = { next: async (): Promise<IteratorResult<number>> => (i < 2 ? { value: i++, done: false } : { value: undefined, done: true }) };
    return own;
  },
};
for await (const x of it) console.log(x);
const gen: Iterable<number> = { *[Symbol.iterator]() { yield 1; yield 2; } };
console.log([...gen]);
const again: Iterable<number> = { [Symbol.iterator]: () => [7, 8][Symbol.iterator]() };
console.log([...again]);
async function all2<T>(it: AsyncIterable<T>): Promise<T[]> { const out: T[] = []; for await (const x of it) out.push(x); return out; }
class Q { items = [1, 2]; [Symbol.asyncIterator](): AsyncIterator<number> { return { next: async () => { const v = this.items.shift(); return v === undefined ? { value: undefined, done: true } : { value: v, done: false }; } }; } }
console.log(await all2(new Q()));
}
