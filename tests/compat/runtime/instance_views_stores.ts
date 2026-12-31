// Generic classes with interfaces, methods and async code used as others of their instances.
export {};
// generic hierarchy, interfaces, statics, async, generators
interface Repo<T> { all(): T[]; add(t: T): void; find(p: (t: T) => boolean): T | undefined; }
class Mem<T> implements Repo<T> { protected items: T[] = []; all() { return this.items; } add(t: T) { this.items.push(t); } find(p: (t: T) => boolean) { return this.items.find(p); } }
class Named<T extends { name: string }> extends Mem<T> { names() { return this.items.map((i) => i.name); } async load(xs: T[]): Promise<number> { for (const x of xs) { await null; this.add(x); } return this.items.length; } *iter(): Generator<T> { yield* this.items; } }
type U = { name: string; age: number };
const r: any = new Named<any>();
r.add({ name: "a", age: 1 });
const n = r as Named<U>;
n.add({ name: "b", age: 2 });
console.log(n.names(), n.find((x) => x.age > 1)?.name, n.all().map((x) => x.age + 1));
n.load([{ name: "c", age: 3 }]).then((k) => { console.log(k, [...n.iter()].map((x) => x.name)); });
const rp = r as Repo<U>; rp.add({ name: "z", age: 9 }); console.log(rp.all().length, rp.find((x) => x.name === "z")!.age);
const use = (x: Named<U>) => x.names().length; const anyUse = use as (x: any) => number; console.log(anyUse(r));
const viaUnknown = use as unknown as (x: unknown) => number; console.log(viaUnknown(r));
function total(xs: Mem<U>[]): number { return xs.reduce((s, m) => s + m.all().length, 0); }
console.log(total([r, new Mem<any>()]), total([r as any]));
const cbs: ((m: Mem<any>) => void)[] = [(m: Mem<U>) => console.log("cb", m.all()[0].age)]; cbs.forEach((c) => c(r));
class Ev<K extends string, P = unknown> { constructor(readonly kind: K, readonly payload: P) {} is<Q>(k: string): this is Ev<K, Q> { return this.kind === k; } }
type H<P> = (e: Ev<string, P>) => void;
class Bus { private hs: Record<string, H<any>[]> = {}; on<P>(k: string, h: H<P>) { (this.hs[k] ??= []).push(h as H<any>); return this; } emit(e: Ev<string, any>) { this.hs[e.kind]?.forEach((h) => h(e)); } }
new Bus().on<number>("n", (e) => console.log("num", e.payload + 1)).on<string>("s", (e) => console.log("str", e.payload.length)).on<{ a: number[] }>("n", (e) => console.log(typeof e.payload));
const b = new Bus().on<number>("n", (e) => console.log("num", e.payload + 1)).on("s", (e: Ev<string, string>) => console.log("str", e.payload.length));
b.emit(new Ev("n", 4)); b.emit(new Ev("s", "four")); b.emit(new Ev<string, any>("s", "five5"));
const hs: H<unknown>[] = []; hs.push(((e: Ev<string, number>) => console.log("h", e.payload * 2)) as H<unknown>); hs[0](new Ev("q", 21)); hs[0](new Ev<string, unknown>("q", 22));
const opt: { h?: (e: Ev<string, any>) => void } = { h: ((e: Ev<string, string>) => console.log(e.payload.toUpperCase())) }; opt.h!(new Ev("a", "up")); opt.h?.(new Ev<string, unknown>("a", "up2") as Ev<string, any>);
class Opt<T> { private constructor(private readonly v: T | null) {} static some<T>(v: T) { return new Opt<T>(v); } static none<T = never>(): Opt<T> { return new Opt<T>(null); } map<U>(f: (v: T) => U): Opt<U> { return this.v === null ? Opt.none() : Opt.some(f(this.v)); } or(d: T): T { return this.v ?? d; } get some(): boolean { return this.v !== null; } }
const os: Opt<any>[] = [Opt.some(1), Opt.none(), Opt.some("x")]; console.log(os.map((o) => o.some), (os[0] as Opt<number>).map((x) => x + 1).or(0), (os[2] as Opt<string>).map((x) => x.length).or(0), (os[1] as Opt<number>).or(7));
const dyn: unknown = os; console.log((dyn as Opt<number>[])[0].map((x) => x * 3).or(1)); const mf = ((o: Opt<number>) => o.or(5)) as (o: Opt<any>) => any; console.log(mf(Opt.none()), mf(os[0]));
