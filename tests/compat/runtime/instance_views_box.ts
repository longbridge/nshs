// A Box<any> used as a Box<string>, through any, unknown, containers and interfaces.
export {};
class Box<T> {
  log: T[] = [];
  constructor(public v: T) {}
  get(): T { return this.v; }
  set(v: T) { this.log.push(this.v); this.v = v; return this; }
  each(f: (v: T, i: number) => void) { [this.v, ...this.log].forEach(f); }
  eq(o: Box<T>): boolean { return this.v === o.v; }
  zip<U>(o: Box<U>): Box<[T, U]> { return new Box([this.v, o.v] as [T, U]); }
  get val(): T { return this.v; }
  set val(v: T) { this.v = v; }
}
class Holder { b: Box<string> = new Box("i"); private _c = new Box("c"); take(b: Box<string>) { return b.get().toUpperCase(); } set c(x: Box<string>) { this._c = x; } get c() { return this._c; } many(...bs: Box<string>[]) { return bs.map((b) => b.v).join(); } opt(b?: Box<string> | null) { return b ? b.val : "none"; } }
const h: any = new Holder();
const ab: Box<any> = new Box<any>("dyn");
console.log(h.take(ab), h.many(ab, new Box("s")), h.opt(ab), h.opt(), h.opt(null));
h.b = ab; console.log((h as Holder).b.get().length, h.b.v);
h.c = ab; console.log((h as Holder).c.val);
h["b"] = new Box<any>("br"); console.log((h as Holder).b.v);
const u: unknown = ab;
function g<T>(x: unknown): Box<T> { return x as Box<T>; }
console.log(g<string>(u).get().length, g<number>(new Box<any>(3)).v + 1);
const s = u as Box<string>;
s.set("two").set("three"); s.val = s.val + "!"; s.v += "?";
s.each((v, i) => console.log(i, v.length));
console.log(ab.v, ab.log, s.eq(new Box("three!?")), s.eq(ab), s === u);
console.log(s.zip(new Box(1)).v);
const o = { inner: { b: ab, list: [ab] } } as { inner: { b: any; list: any[] } };
const o2 = o as unknown as { inner: { b: Box<string>; list: Box<string>[] } };
console.log(o2.inner.b.get(), o2.inner.list[0].get().length, o2.inner.list.map((b) => b.val));
const tup: any = [ab, 1]; const [tb, n] = tup as [Box<string>, number]; console.log(tb.get(), n);
const rec: any = { a: ab }; const r2 = rec as Record<string, Box<string>>; for (const k in r2) console.log(k, r2[k].get());
const un: any = ab; const uu = un as Box<string> | string; console.log(typeof uu === "string" ? uu : uu.get());
console.log((un as Box<string> | null)?.get(), (un as Box<string> | undefined)!.v);
const m = new Map<string, any>(); m.set("a", ab); const mm = m as Map<string, Box<string>>; console.log(mm.get("a")!.get()); for (const [k, v] of mm) console.log(k, v.v);
const p: Promise<any> = Promise.resolve(ab); (p as Promise<Box<string>>).then((b) => console.log("p", b.get()));
async function f(): Promise<Box<string>> { return p; } f().then((b) => console.log("f", b.v.length));
const fn = ((b: Box<string>, m: Map<string, number>, st: Set<string>) => b.get() + m.get("a") + st.size) as (...a: any[]) => any;
console.log(fn(ab, new Map<string, any>([["a", 2]]), new Set<any>(["a"])));
const cb: (x: any) => string = (b: Box<string>) => b.v; console.log(cb(ab), [ab].map(cb));
interface HasV { v: string; get(): string } const hv: HasV = ab as Box<string>; console.log(hv.v, hv.get()); const hv2: HasV = s; console.log(hv2.v, hv2.get());
const hv3 = u as HasV; console.log(hv3.v, hv3.get());
class Pair<A, B> { constructor(public a: A, public b: B) {} swap(): Pair<B, A> { return new Pair(this.b, this.a); } }
const pa: any = new Pair<any, any>(1, "x"); const ps = pa as Pair<number, string>; console.log(ps.swap().a.length, ps.swap().b + 1);
