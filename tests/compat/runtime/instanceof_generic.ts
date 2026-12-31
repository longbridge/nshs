// instanceof of generic classes for values of base classes and object types.
export {};
class Box<T> { constructor(public v: T) {} }
class Sub extends Box<number> {}
class Mid<A, B> extends Box<A> { constructor(a: A, public b: B) { super(a); } }
const xs: unknown[] = [new Box(1), new Box("a"), new Sub(3), new Mid(1, "z"), 3, null, {}];
for (const x of xs) console.log(x instanceof Box, x instanceof Mid, x instanceof Sub);
const bs: Box<any>[] = [new Box(1), new Mid(2, "q"), new Mid<any, any>(3, 4), new Sub(9)];
for (const b of bs) { if (b instanceof Mid) console.log("mid", b.b, b.v); else console.log("no", b.v); }
const ns: Box<number>[] = [new Box(1), new Mid(2, "q"), new Sub(3)];
console.log(ns.filter((b) => b instanceof Mid).length, ns.map((b) => b instanceof Mid ? b.v + 1 : b.v));
const os: object[] = [new Box(1), {}, []]; console.log(os.map((o) => o instanceof Box ? o.v : "-"));
interface HasV { v: number } const hs: HasV[] = [new Box(1), { v: 2 }]; console.log(hs.map((h) => h instanceof Box ? "box" + h.v : "obj" + h.v));
class Foo { f = 1; } const u: (Foo | Box<string> | null)[] = [new Foo(), new Box("s"), null]; for (const x of u) console.log(x instanceof Box ? x.v.length : x instanceof Foo ? x.f : x);
class P0 {} class P1<T> extends P0 { constructor(public t: T) { super(); } }
const ps: (P0 | P1<number>)[] = [new P0(), new P1("s"), new P1(3)]; for (const p of ps) if (p instanceof P1) console.log(p.t, typeof p.t);
function g<T>(x: P0 | T): string { return x instanceof P1 ? "p1" : x instanceof P0 ? "p0" : "t"; } console.log(g(1), g(new P0()), g(new P1(1)), g<string>(new P1("a")), g("z"));
const e = new P1(1) as P0; console.log(!(e instanceof P1), e instanceof P1 && e.t);
