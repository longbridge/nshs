// Methods set on objects: each has its own from then on, seen wherever the
// method is (calls in its class, interfaces, `any`, listings, `super`).
{
  const obj = { n: 1, inc() { this.n++; return this.n; } }; const old = obj.inc; obj.inc = function () { return old.call(this) * 10; }; console.log(obj.inc(), obj.n);
  abstract class A { abstract go(): string; run() { return this.go(); } } class B extends A { go() { return "b"; } } const b: A = new B(); b.go = () => "patched"; console.log(b.run());
}
{
  class B { n = 0; constructor() { this.inc = this.inc.bind(this); } inc() { this.n++; return this.n; } get name() { return "x"; } }
  class P { v = 1; f(a: number, b = 2) { return a + b + this.v; } async g() { return this.v; } }
  const b = new B(); const p = new P(); const p2 = new P();
  console.log(Object.keys(b), Object.keys(p), JSON.stringify(b), "inc" in b, Object.hasOwn(b, "inc"), Object.hasOwn(p, "f"), "f" in p);
  for (const k in b) console.log(k); for (const k in p) console.log(k);
  console.log({ ...b }, { ...p }, Object.keys({ ...b }).join(), Object.entries(b).length);
  const { n, ...rest } = b; console.log(n, Object.keys(rest));
  p.f = function (this: P, a) { return a * 100 + this.v; }; p.g = async () => 9;
  console.log(p.f(1), p2.f(1), await p.g(), await p2.g(), Object.keys(p), Object.keys(p2), p.f === p2.f, p2.f === new P().f, p.f === p.f);
  console.log(p2.f.name, p2.g.name, B.prototype.inc.call(Object.assign(new B(), { n: 5 })), typeof p.f, p.f.length, p2.f.length);
  delete (p as any).f; console.log(p.f(1), Object.keys(p)); Object.defineProperty(p, "f", { value: () => 7, writable: true, configurable: true, enumerable: true }); console.log(p.f(1), Object.keys(p));
  (p2 as any)["f"] = () => 8; console.log(p2.f(3)); const key = "f" as const; p2[key] = () => 11; console.log(p2.f(3), (p2 as any).f(3), (p2 as any)[key](1));
  const { inc } = b; inc(); console.log(b.n, [1, 2].map(b.inc).join()); const c = Object.assign(new P(), { f: () => 77 }); console.log(c.f(1));
  class Q extends P { f(a: number) { return super.f(a) + 1000; } } const q = new Q(); console.log(q.f(1)); const o = q.f; q.f = (a) => o.call(q, a) + 1; console.log(q.f(1), q instanceof P);
  const saved = console.log(q) as unknown; console.log(p2); try { b.inc = null as any; b.inc(); } catch (e) { console.log((e as Error).constructor.name); }
}
{
  class M { v = 2; #o?: (n: string) => number; impl(n: string) { return n.length * 10 + this.v; } get m(): (n: string) => number { return this.#o ?? this.impl; } set m(f: (n: string) => number) { this.#o = f; } }
  interface P { m(n: string): number } interface Q { m?(n: string): number }
  const x = new M(); const p: P = x; const q: Q = x; console.log(x.m("a"), p.m("ab"), q.m?.("abc"), (x as any).m("a"));
  x.m = (n) => 7; console.log(x.m("a"), p.m("ab"), q.m?.("abc"), (x as any).m("a"));
  class N extends M { impl(n: string) { return super.impl(n) + 1000; } } const n = new N(); console.log(n.m("a"), JSON.stringify(n), Object.keys(n).join());
  const orig = n.m; n.m = (s) => orig.call(n, s) + 1; console.log(n.m("a"));
  const o2 = n.m.bind(n); n.m = function (this: M, s) { return o2(s) + this.v; }; console.log(n.m("a"));
}
{
  function k(z: number) { class L { static q = z; static make(n: number) { return n + L.q; } inc() { return z; } } L.make = (n) => n * 10; const l = new L(); l.inc = () => 5; return [L.make(2), l.inc(), new L().inc(), Object.keys(L).join()]; } console.log(k(3));
  const E = class { m() { return 1; } static s() { return 1; } }; const e = new E(); e.m = () => 2; E.s = () => 9; console.log(e.m(), E.s(), new E().m());
  class T { a = 1; ["x-y"]() { return 1; } "q"() { return 2; } #p() { return 3; } p() { return this.#p(); } protected z() { return 4; } zz() { this.z = () => 40; return this.z(); } } const t = new T(); t["x-y"] = () => 10; t.q = () => 20; t.p = () => 30; console.log(t["x-y"](), t.q(), t.p(), t.zz(), t);
  ({ a: t.a, q: t.q } = { a: 5, q: () => 21 }); console.log(t.a, t.q()); [t.p] = [() => 31]; console.log(t.p());
  interface Sh { area(): number; name?: string } class Sq implements Sh { constructor(public s: number) {} area() { return this.s * this.s; } } const shs: Sh[] = [new Sq(2), { area() { return 7; } }]; for (const s of shs) { const old = s.area.bind(s); s.area = () => old() + 1; } console.log(shs.map((s) => s.area()));
  function mix<T extends { area(): number }>(x: T) { const o = x.area.bind(x); x.area = () => o() * 2; return x; } console.log(mix(new Sq(3)).area(), mix({ area: () => 4 }).area());
  function deb(_t: any, _k: string, d: any) { return d; } class X { n = 0; tick(this: X, by = 1) { this.n += by; return this.n; } } const x = new X(); const org = x.tick; x.tick = function (by) { return org.call(this, by) + 100; }; console.log(x.tick(), x.tick(5), x.n);
}
{
  interface P { m?(n: string): number }
  class M implements P { v = 2; m(n: string) { return n.length * 10 + this.v; } }
  const p: P = new M(); p.m = (n) => 7; console.log(p.m("a"), JSON.stringify(p), new M().m("a"));
}
{
  class M { v = 2; m(n: string) { return n.length * 10 + this.v; } }
  const p = new M(); p.m = (n) => 7; console.log(p.m("a"), JSON.stringify(p), new M().m("a"));
}
{
  const o = { v: 1, m() { return this.v; } }; const orig = o.m; o.m = () => 5; console.log(o.m(), orig === o.m, JSON.stringify(o));
  interface S { log(s: string): string } const s: S = { log: (x) => x }; const old = s.log; s.log = (x) => "[" + old(x) + "]"; console.log(s.log("a"));
}
{
  interface S { log: (s: string, n?: number) => string; }
  class C implements S { p = "c"; log(s: string, n = 1) { return this.p + s + n; } }
  const all: S[] = [new C(), { log: (x) => x }, { log(x) { return x + "m"; } }];
  for (const s of all) { const old = s.log; const o = s; s.log = (x) => "[" + old.call(o, x) + "]"; console.log(s.log("a")); }
}
