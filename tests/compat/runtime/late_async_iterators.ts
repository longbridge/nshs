// Async iterators of classes used as async generators.
class S { async *m(): AsyncGenerator<number> { yield 1; yield 2; } k(): AsyncIterableIterator<number> { return this.m(); } }
interface I { k(): AsyncGenerator<number>; }
class N { i = 0; k() { const self = this; return { next: async () => ({ value: self.i++, done: self.i > 3 }), [Symbol.asyncIterator]() { return this; } }; } }
async function main(a: unknown) {
  for await (const x of (a as I).k()) console.log(x);
}
main(new S()).then(() => main(new N()));
