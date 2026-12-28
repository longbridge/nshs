export {};
function app(start: number) {
  let count = start;
  const log: string[] = [];
  const track = <T,>(x: T, name = "x"): T => { count++; log.push(`${name}=${x}`); return x; };
  function last<T extends { n: number }>(xs: T[]): T | undefined { track(xs.length, "len"); return xs[xs.length - 1]; }
  const deep = <T,>(x: T, d: number): T[] => (d <= 0 ? [track(x)] : [...deep(x, d - 1), x]);
  const r1 = track({ n: 4 }).n + track(1); const r2 = last([{ n: 1, s: "q" }])?.s; const r3 = deep("z", 2);
  const inner = () => { const again = () => track(true, "b"); return again(); };
  const mapped = [1, 2].map((v) => track(v)); const asValue: (n: number) => number = track; const viaCb = [5, 6].map((v) => track<number>(v));
  return { r1, r2, r3, i: inner(), mapped, v: asValue(9), viaCb, count, log };
}
console.log(app(10)); console.log(app(0).count);
const fs: (() => string)[] = []; for (let i = 0; i < 3; i++) { const show = <T,>(x: T) => `${i}:${x}`; fs.push(() => show("a") + show(1)); } console.log(fs.map((f) => f()));
{
 { async function retry<T>(f: () => Promise<T>): Promise<T> { return await f(); } function id<T>(x: T): T { return x; } (async () => { console.log(id(3), await retry(async () => 2)); })(); }
function outer() { const k = 5; function gen<T>(x: T): [T, number] { return [x, k]; } const f = () => gen("a"); return (async () => { await null; return [f(), gen(true)]; })(); } outer().then((x) => console.log(x));
}
{

function early() { const k = 2; console.log(times(3), wrap("a")); return wrap(k); function times<T extends number>(x: T): number { return x * k; } function wrap<T>(x: T): { v: T; k: number } { return { v: x, k }; } } console.log(early());
class Box { base = 7; run() { const add = <T extends number>(x: T) => x + this.base; return add(1) + [1, 2].map((v) => add(v)).length; } static s = 3; } console.log(new Box().run());
function outer<U>(u: U) { const pair = <T,>(t: T): [T, U] => [t, u]; return [pair(1), pair("s")] as const; } console.log(outer(true), outer("w"));
async function load() { let n = 0; const fetchIt = async <T,>(v: T, ms = 1): Promise<T> => { n++; await new Promise((r) => setTimeout(r, ms)); return v; }; function* gen<T>(x: T) { yield x; yield n; } const [a, b] = await Promise.all([fetchIt(1), fetchIt("b")]); return [a, b, n, [...gen("g")]]; } load().then((x) => console.log(x));
}
{

function f(k: number) { class A { m() { return { f() { return k; }, g: function () { return [1].map(() => k); } }; } n() { function q() { return k++; } return q() + q(); } } const a = new A(); return [a.m().f(), a.m().g(), a.n(), k]; } console.log(f(3));
function g(xs: unknown[]) { const isNum = (x: unknown): x is number => typeof x === "number"; function isStr(x: unknown): x is string { return typeof x === "string"; } const isArr = <T,>(x: T | T[]): x is T[] => Array.isArray(x) && xs.length > 0; const n = xs.map((x) => (isNum(x) ? x + 1 : isStr(x) ? x.length : -1)); const v: number | number[] = [1] as number | number[]; if (isArr(v)) n.push(v.length); function ass(x: unknown): asserts x is string { if (!isStr(x)) throw new Error("no"); } const u = xs[1]; ass(u); const inner = () => { const w = xs[1]; ass(w); return w.length; }; return [n, u.toUpperCase(), inner()]; } console.log(g([1, "abc", true]));
function over() { function p(x: string): string; function p(x: number): number; function p(x: string | number) { return x; } const c = () => p("a").length + p(3); return c(); } console.log(over());
}
{
function outer(k: number, s: string) { class L { v = k; w() { return s + k; } } return L; }
const K = outer(3, "a"); console.log(new K().v); const list = [outer(1, "x"), outer(2, "y")]; console.log(list.map((c) => new c().v), list.map((c) => new c().w()), list[0] === list[1]);
function id(k: number) { class L { v = k; } const m = new Map<unknown, string>(); m.set(L, "one"); console.log(m.get(L), L === L); return L; } id(1); id(2);
const make = (greet: string) => class { hi(n: string) { return `${greet} ${n}`; } }; const A = make("hi"), B = make("yo"); console.log(new A().hi("a"), new B().hi("b"), new A().hi("c"), new B() instanceof B);
function counter() { let n = 0; class C { inc() { return ++n; } } return { C, get: () => n }; } const c1 = counter(), c2 = counter(); new c1.C().inc(); new c1.C().inc(); new c2.C().inc(); console.log(c1.get(), c2.get());
function base(x: number) { class P { p = x; } class Q extends P { q = x * 2; } return [P, Q] as const; } const [P1, Q1] = base(1), [P2, Q2] = base(5); console.log(new Q1().p, new Q1().q, new Q2().p, new Q2().q, new P1().p, new P2().p);
function gen<T>(d: T) { return class { get(): T { return d; } }; } const G1 = gen(1), G2 = gen("s"), G3 = gen(2); console.log(new G1().get() + 1, new G2().get(), new G3().get());
}
