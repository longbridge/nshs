// Promises converted by the entries of an interface.
interface Loader<T> { load(k: string): Promise<T | undefined>; all(): Promise<Iterable<T>>; maybe(): T | Promise<T>; pages(): AsyncIterable<T[]>; }
class Mem { constructor(private d: Record<string, number>) {}
  async load(k: string) { return this.d[k]; }
  all() { return Promise.resolve(new Set(Object.values(this.d)).values()); }
  maybe() { return Promise.resolve(7); }
  async *pages() { yield [1, 2]; yield [3]; } }
class Sync { load(k: string) { return Promise.resolve(k.length); } async all() { return [1]; } maybe() { return 8; } pages() { return (async function* () { yield [9]; })(); } }
async function use(u: unknown) {
  const l = u as Loader<number | string>;
  console.log(await l.load("aa"), await l.load("zz"), [...await l.all()], await l.maybe());
  for await (const p of l.pages()) console.log(p);
  const r = await Promise.all([l.load("aa"), l.maybe()]); console.log(r);
  await l.load("aa").then((x) => { throw new Error("e" + x); }).catch((e: Error) => console.log(e.message)).finally(() => console.log("fin"));
}
use(new Mem({ aa: 5, b: 6 })).then(() => use(new Sync()));
