// Results of generic classes converted by the entries of an interface.
class Box<T> { constructor(public v: T) {} get(): T { return this.v; } map<U>(f: (x: T) => U): Box<U> { return new Box(f(this.v)); } set(x: T) { this.v = x; } }
class Src { box() { return new Box(1); } boxes() { return [new Box("a"), new Box("b")]; } later() { return Promise.resolve(new Box(2)); } it() { return new Set([1, 2]).values(); } ent() { return new Map([["k", new Box(5)]]).entries(); } }
interface Want { box(): Box<number | string>; boxes(): Box<string | null>[]; later(): Promise<Box<number | undefined>>; it(): Generator<number | string>; ent(): Generator<[string, Box<number>]> }
async function run(u: unknown) {
  const w = u as Want;
  const b = w.box();
  console.log(b.get(), b.v, b instanceof Box);
  b.set(4);
  console.log(b.map((x) => typeof x).get());
  console.log(w.boxes().map((x) => x.get()));
  const l = await w.later();
  console.log(l.get());
  for (const x of w.it()) console.log(x);
  for (const [k, x] of w.ent()) console.log(k, x.get(), x.map((n) => n * 2).v);
}
run(new Src());
