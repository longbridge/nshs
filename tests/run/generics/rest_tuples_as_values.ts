export {};
function log(...a: [number, string]) { console.log(a.length, a[0], a[1]); }
log(1, "x");
const g: (n: number, s: string) => void = log; g(2, "y");
const h = log; h(3, "z");
[1, 2].forEach((x) => log(x, "each"));
function call<F extends (...args: never[]) => unknown>(f: F, ...args: Parameters<F>): ReturnType<F> { return (f as (...a: unknown[]) => unknown)(...args) as ReturnType<F>; }
console.log(call((a: number, b: number) => a + b, 1, 2));
const t: [number, string] = [7, "t"]; log(...t); h(...t);
function outer(cb: (...xs: [string, number?]) => void) { cb("a"); cb("b", 2); }
outer((s, n) => console.log(s, n)); outer((...xs) => console.log(xs[0]));
class Q { constructor(...a: [string, number]) { console.log("Q", a[0], a[1]); } m(...a: [boolean]) { return a[0]; } }
console.log(new Q("q", 1).m(true));
const mm = new Q("r", 2); const bound = (...a: [boolean]) => mm.m(...a); console.log(bound(false));
const wrap = <T extends (...a: any[]) => any>(fn: T) => ((...a: Parameters<T>): ReturnType<T> => fn(...a)); console.log(wrap((s: string, n: number) => s.repeat(n))("ab", 2));
function once<T extends unknown[]>(f: (...a: T) => void) { let done = false; return function (...a: T) { if (!done) { done = true; f(...a); } }; }
const o = once((x: string) => console.log("once", x)); o("1"); o("2");
async function retry<A extends unknown[], R>(f: (...a: A) => Promise<R>, ...a: A): Promise<R> { return await f(...a); }
retry(async (x: number, y: number) => x * y, 6, 7).then((v) => console.log(v));
const as = <A extends unknown[]>(f: (...a: A) => Promise<void>) => async (...a: A) => { await f(...a); };
as(async (n: number) => console.log("as", n))(9);
class R { m(...a: [string, number]) { return a[0] + a[1]; } } class R2 extends R { get f() { return super.m; } }
const rm = new R().m; console.log(rm("m", 1), ["k"].map(new R2().f as (s: string, i: number) => string));
