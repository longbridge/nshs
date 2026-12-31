// Defaults of parameters with functions, patterns, this and calls.
export {};
class Q {
  k = 5;
  run(n: number) { const f = (a = this.k, b = a + n) => a + b; return [f(), f(1), f(1, 1)]; }
  each = (a = this.k) => a * 2;
  nest() { return () => { const g = (z = this.k + 1) => z; return g(); }; }
}
console.log(new Q().run(2), new Q().each(), new Q().nest()());
function o1(cfg: { n: number; s?: string }) { const { n } = cfg; let c = 0; const inc = (by = n, tag = cfg.s ?? "none") => { c += by; return tag + c; }; inc(); inc(2, "t"); return [inc(), c]; }
console.log(o1({ n: 3 }), o1({ n: 1, s: "S" }));
function clo(a: number, get = () => a, inc = () => { a++; }) { a = a * 10; inc(); return [a, get()]; }
console.log(clo(1), clo(2, () => 7));
const clo2 = (a: number, get = () => a, set = (v: number) => { a = v; }) => { set(a + 1); return get(); };
console.log(clo2(1), clo2(1, () => 9));
class C3 {
  constructor(a: number, public get = () => a, set = (v: number) => { a = v; }) { set(a + 5); }
  m(a: number, get = () => a) { a++; return get(); }
}
console.log(new C3(1).get(), new C3(1).m(4));
async function as1(a: number, { b = a } = {}, c = b + 1, d = async () => a + c) { await null; a = 100; return await d(); }
(async () => { console.log(await as1(1)); for await (const x of ag({ n: 2 })) console.log(x); })();
async function* ag({ n }: { n: number }, m = n * 2) { yield n; yield m; }
const table = { mul: (a: number, b = a) => a * b, deep: { f({ x = 1 } = {}, y = x) { return x + y; } } };
console.log(table.mul(3), table.mul(3, 2), table.deep.f(), table.deep.f({ x: 4 }), table.deep.f({}, 9));
function dflt(a = 1, b = a, c = b, d = [a, b, c]) { return d; }
console.log(dflt(), dflt(2), dflt(2, 3), dflt(2, 3, 4), dflt(undefined, 5));
const args: [number, number] = [7, 8];
console.log(dflt(...args));
function opt(o: { v?: number }, v = o.v ?? 10, neg = -v, big = v > 5) { return `${v}${neg}${big}`; }
console.log(opt({}), opt({ v: 1 }), opt({}, 2));
function un(a: string | number, b = typeof a === "string" ? a.length : a, c = a) { return [b, c]; }
console.log(un("abc"), un(4));
function gg<T, K extends keyof T>(o: T, k: K, v = o[k], f = (x: T[K]) => [x, v]) { return f(o[k]); }
console.log(gg({ a: 1 }, "a"), gg({ a: "s" }, "a", "z"));
const cb = [3, 1, 2].map(function (x, i, all, m = all.length + x) { return m + i; });
console.log(cb);
function vv(a: number[], first = a[0], last = a[a.length - 1], { length } = a) { return [first, last, length]; }
console.log(vv([1, 2, 3]));
interface Opt { a: number; b?: string }
function ov({ a, b = "d" + a }: Opt, c = b + a, ...rest: number[]) { return [a, b, c, rest.length]; }
console.log(ov({ a: 1 }), ov({ a: 1, b: "q" }, "c", 1, 2));
const f2: (o: Opt) => unknown = ov;
console.log(f2({ a: 9 }));
let n = 0;
const next = () => ++n;
function order({ p = next() } = {}, q = next(), r = next()) { return [p, q, r]; }
console.log(order(), order({ p: 0 }), order({}, 50));
class Ord {
  constructor(public a = next(), { b = next() } = {}, public c = next(), readonly d = b) {}
}
const od = new Ord();
console.log(od.a, od.c, od.d);
class Err2 extends Error {
  constructor(msg: string, readonly code = msg.length, public info = { msg, code }) { super(msg); this.name = "Err2"; }
}
const e2 = new Err2("boom");
console.log(e2.code, e2.info, `${e2}`);
class P1 { constructor(protected v: number, readonly w = v * 2) {} }
class P2 extends P1 {
  constructor(v: number, z = v + 1) { super(z); }
  sum() { return this.v + this.w; }
}
class P3 extends P2 {}
console.log(new P2(1).sum(), new P3(1).sum(), new P3(1, 1).sum());
