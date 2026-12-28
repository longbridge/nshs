function g(x: any): string { return typeof x[Symbol.iterator] + " " + typeof x[Symbol.asyncIterator]; }
class C { *[Symbol.iterator](): IterableIterator<number> { yield 1; } }
function* gen(): Generator<number> { yield 1; }
async function* ag(): AsyncGenerator<number> { yield 1; }
console.log(g([1]), g("s"), g(new Map([[1, 2]])), g(new Set([1])), g(new C()), g(gen()), g(ag()), g({}), g(new Uint8Array(1)), g(5));
const it: any = [1, 2]; const i = it[Symbol.iterator](); console.log(i.next().value);
console.log(typeof it.map, typeof ("s" as any).slice);
class P { x: any = undefined; get g(): any { return undefined; } m(): void {} }
const p: any = new P(); const o: any = { a: undefined, f() { return 1; }, h: () => 2 };
console.log(typeof p.x, typeof p.g, typeof p.m, typeof p.zz, typeof o.a, typeof o.f, typeof o.h, typeof o.b);
const n: any = null; console.log(typeof n?.x); try { console.log(typeof n.x); } catch (e) { console.log(e.name); }
function isThenable(v: unknown): boolean { return typeof (v as any)?.then === "function"; }
console.log(isThenable(Promise.resolve(1)), isThenable(null), isThenable({ then: 1 }), isThenable({ then() {} }));
if (typeof p.m === "function") p.m();
switch (typeof o.f) { case "function": console.log("fn"); }
const v2: any = Promise.resolve(1);
console.log("then" in v2, "catch" in v2, typeof v2.then, typeof v2?.then);
class Q<T> { then<R>(f: (x: T) => R): R | null { return null; } k(): void {} }
const q: any = new Q<number>(); console.log("then" in q, "k" in q, typeof q.then);
const a2: any = { b: { c() {} } }; const u: any = {};
console.log(typeof a2?.b?.c, typeof u?.b?.c, typeof a2.b?.c, typeof u.b?.c?.d);
