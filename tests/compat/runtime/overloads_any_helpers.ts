// Overloaded helpers whose implementation takes and gives `any`.
const a: any = 5, s: any = "s", o: any = { x: 1, f: (n: number) => n * 2 }, u: any = undefined;
type Cb<T> = (v: T) => void;
function on(e: "num", f: Cb<number>): string; function on(e: "str", f: Cb<string>): string; function on(e: string, f: Cb<any>): string { f(e === "num" ? 1 : "one"); return e; }
on("num", (v) => console.log(v + 1)); on("str", (v) => console.log(v.length)); on(s === "s" ? "num" : ("str" as any), o.f); on(s as any, (v: any) => console.log(typeof v));
function memo<T>(f: () => T): () => T; function memo<T, K>(f: () => T, key: K): () => T; function memo(f: any, key?: any): any { let c: any, has = false; return () => { if (!has) { c = f(); has = true; } return c; }; }
const m1 = memo(() => a); console.log(m1() + 1); const m2 = memo(() => o.f, a); console.log(m2()(4)); const m3 = memo(() => ({ v: a, w: [s] })); console.log(m3().v, m3().w[0]);
function get<T>(url: string): Promise<T>; function get<T>(url: string, opts: { raw: true }): Promise<string>; async function get(url: string, opts?: any): Promise<any> { return opts?.raw ? "raw" : JSON.parse('{"id":1}'); }
function pick<T, K extends keyof T>(x: T, k: K): T[K]; function pick(x: any, k: string): any; function pick(x: any, k: any): any { return x[k]; }
console.log(pick(o, "x"), pick({ q: a }, "q"), pick(a, "zz"), pick({ q: 1 }, s));
function wrap(x: null | undefined): null; function wrap<T>(x: T): { v: T }; function wrap(x: any): any { return x == null ? null : { v: x }; }
console.log(wrap(a), wrap(u), wrap(null), wrap(1).v + 1, wrap(a)?.v);
function each<T>(xs: T[], f: (x: T, i: number) => void): void; function each<T>(xs: Record<string, T>, f: (x: T, k: string) => void): void; function each(xs: any, f: any): void { if (Array.isArray(xs)) xs.forEach((x, i) => f(x, i)); else for (const k in xs) f(xs[k], k); }
each([a, s], (x, i) => console.log(x, i)); each(o as any, (x, k) => console.log(typeof x, k)); each({ p: a }, (x, k) => console.log(x, k)); each([1, 2] as any, (x: any, i: any) => console.log(x, i));
class Ev { on(e: "a", f: (n: number) => void): this; on(e: "b", f: (s: string) => void): this; on(e: string, f: (x: any) => void): this { f(e === "a" ? 1 : "b"); return this; } }
new Ev().on("a", (n) => console.log(n)).on("b", o.g ?? ((q: any) => console.log(q))).on(s === "s" ? ("a" as any) : a, (z: any) => console.log(z));
function comp<A, B>(f: (a: A) => B): (a: A) => B; function comp<A, B, C>(f: (a: A) => B, g: (b: B) => C): (a: A) => C; function comp(...fs: any[]): any { return (x: any) => fs.reduce((v, f) => f(v), x); }
console.log(comp((x: number) => a + x)(1), comp((x: number) => o, (y) => y.x)(1), comp(o.f)(2), comp(o.f, (x) => [x])(3));
interface Two { h(x: number): number; h(x: string): string } const two: Two = { h(x: any): any { return x; } }; console.log(two.h("q"), two.h(1), two.h(a));
function rest(...x: number[]): number; function rest(...x: any[]): number; function rest(...x: any[]): number { return x.length; } console.log(rest(a, s), rest(...[a, s]), rest(...(o.l ?? [1])), rest(1, 2));
async function main() { const r = await get<{ id: number }>("u"); console.log(r.id, await get("u", { raw: true }), ((await get(s)) as any).id, (await get<any>("k")).id); const g = async () => a; console.log(await Promise.all([g(), 1])); }
main();

const cb: { (f: () => number): string; (f: () => string): string } = (f: () => any) => typeof f(); console.log(cb(() => s), cb(() => a), cb(() => o.x));
