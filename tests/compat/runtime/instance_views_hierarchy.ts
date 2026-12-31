// Generic class hierarchies used as others of their instances.
export {};
// objects of anonymous/expr classes, subclass generics fixed args, inheritance chain
class Base<T> { constructor(protected v: T) {} read(): T { return this.v; } describe() { return "B:" + String(this.read()); } }
class Mid<T, U> extends Base<T> { constructor(v: T, public u: U) { super(v); } describe() { return "M:" + String(this.u) + super.describe(); } pair(): [T, U] { return [this.v, this.u]; } }
class Leaf extends Mid<string, number> { describe() { return "L:" + super.describe(); } }
const k = ((b: Base<string>) => b.describe() + b.read().length) as (x: unknown) => string;
console.log(k(new Leaf("ab", 1)), k(new Mid<any, any>("cd", 2)), k(new Base<any>("ef")), k(new Base("gh")));
const k2 = ((b: Mid<string, number>) => b.pair()[1] + 1) as (x: any) => number;
console.log(k2(new Leaf("ab", 1)), k2(new Mid<any, any>("cd", 2)));
const xs: unknown[] = [new Leaf("x", 1), new Mid<any, number>("y", 2)];
for (const x of xs as Mid<string, number>[]) console.log(x.describe(), x.u.toFixed(1));
console.log((xs as Base<any>[]).map((b) => b.read()));
const js = JSON.parse('{"a":[1]}'); const bj = new Base(js); const tj = ((b: Base<{ a: number[] }>) => b.read().a[0]) as (b: any) => any; console.log(tj(bj));
abstract class Shape<P> { abstract props: P; abstract area(): number; with(p: Partial<P>): this { Object.assign(this.props as any, p); return this; } }
class Sq extends Shape<{ s: number }> { props = { s: 2 }; area() { return this.props.s ** 2; } }
const sh: Shape<any>[] = [new Sq()]; const f = ((s: Shape<{ s: number }>) => s.with({ s: 3 }).area()) as (s: Shape<any>) => number; console.log(sh.map(f));
class Emitter<E extends Record<string, any>> { private h: { [K in keyof E]?: ((v: E[K]) => void)[] } = {}; on<K extends keyof E>(k: K, f: (v: E[K]) => void) { (this.h[k] ??= []).push(f); return this; } emit<K extends keyof E>(k: K, v: E[K]) { this.h[k]?.forEach((f) => f(v)); } }
const em = new Emitter<{ a: number; b: string }>(); em.on("a", (v) => console.log("a", v + 1)).on("b", (v) => console.log("b", v.length));
const anyEm = em as unknown as Emitter<any>; anyEm.emit("a", 1); anyEm.emit("b", "xyz");
const C = class<T> { constructor(public z: T) {} }; const cz: any = new C<any>(4); console.log((cz as InstanceType<typeof C<number>>).z + 1);
