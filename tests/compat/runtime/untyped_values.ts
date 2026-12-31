// Values of type any and unknown: arrays used as arrays of more types, conversions, JSON.

// Views basic.
{
  const ns = [3, 1, 2]; function f(xs: any[]) { xs.push(9); xs[0] = 7; return xs.length; } console.log(f(ns), ns);
  function g(xs: readonly unknown[]) { let s = ""; for (const x of xs) s += x; for (let i = 0; i < xs.length; i++) s += typeof xs[i]; return s; } console.log(g(ns), g([true, false]), g(["a"]));
  function h(xs: (number | string)[]) { xs.sort(); xs.reverse(); xs.unshift(5); xs.splice(1, 1, 8, 8); return xs.map((x) => x + "!"); } console.log(h(ns), ns);
  function k(xs: any[]) { return [xs.pop(), xs.shift(), xs.indexOf(8), xs.includes(8), xs.slice(1), xs.concat(["z"]), [...xs, "q"], xs.filter((x) => x > 7), xs.find((x) => x === 8), xs.join("-"), xs.at(-1), xs.some((x) => x == 8), xs.reduce((a, b) => a + b, 0)]; } console.log(k(ns), ns);
  const u: (number | string)[] = ns; const v: any[] = ns; const w: unknown[] = ns; v.push(100); console.log(u.length, w.length, ns.length, u[u.length - 1], u === ns, v === u);
  const [a, b, ...c] = v; console.log(a, b, c); v.length = 1; console.log(ns); v.fill(4); console.log(ns, Array.isArray(v), JSON.stringify(v), String(v));
}

// Views objects.
{
  const o = { l: [1, 2], m: [[1], [2, 3]], b: [true] }; function p(x: { l: any[]; m: readonly any[][]; b: unknown[] }) { x.l.push(5); x.m[0].push(6); return x.b[0]; } console.log(p(o), o);
  class S<T> { items: T[] = []; add(...xs: T[]) { this.items.push(...xs); return this; } } const s = new S<any>(); s.items = [1, 2]; s.add("a"); console.log(s.items);
  interface Col { data: readonly (number | string | null)[] } const col: Col = { data: [1, 2, 3] }; const nums = [4, 5]; const col2: Col = { data: nums }; nums.push(6); console.log(col.data.length, col2.data, col2.data.map((x) => typeof x));
  function count(...xs: any[]) { return xs.length; } console.log(count(...nums), Math.max(...nums), count(nums));
  const rec: Record<string, any[]> = {}; rec.a = nums; rec.a.push(1); console.log(nums, rec.a.length);
}

// Views hot.
{
  const big: number[] = []; for (let i = 0; i < 20000; i++) big.push(i); function sum(xs: readonly unknown[]) { let t = 0; for (let i = 0; i < xs.length; i++) { const x = xs[i]; if (typeof x === "number") t += x; } return t; } let z = 0; for (let i = 0; i < 20; i++) z += sum(big); console.log(z, sum(["a", 1]));
  function bub(xs: any[]) { for (let i = 0; i < xs.length; i++) for (let j = 0; j + 1 < xs.length - i; j++) if (xs[j] > xs[j + 1]) { const t = xs[j]; xs[j] = xs[j + 1]; xs[j + 1] = t; } return xs; } console.log(bub([5, 3, 4]), bub(["b", "a"]), bub([2, 1].map((x) => x * 2)));
}

// Views generic.
{
  function first<T>(xs: readonly T[]): T | undefined { return xs[0]; } console.log(first([1, 2]), first<any>([3]), first<number | string>(big2())); function big2() { return [8]; }
  function flat(xs: any[]): any[] { return xs.reduce((a: any[], x: any) => a.concat(Array.isArray(x) ? flat(x) : x), []); } console.log(flat([1, [2, [3, 4]], "a"]), flat([1, 2]));
  const isEmpty = (v: any[] | string | null) => !v || v.length === 0; console.log(isEmpty([1]), isEmpty([]), isEmpty(""), isEmpty([1].filter((x) => x > 1)));
  function eq(a: unknown[], b: unknown[]) { return a.length === b.length && a.every((x, i) => Object.is(x, b[i])); } console.log(eq([1, 2], [1, 2]), eq([1], ["1"]), eq([true], [true])); const ar: any[] = [1, 2].map((x) => x); ar.push(3); console.log(ar);
  const cb = (fn: (xs: any[]) => number, xs: number[]) => fn(xs); console.log(cb((x) => x.length, [1, 2, 3])); const mm = new Map<string, any[]>([["a", [1]]]); mm.get("a")!.push(2); console.log(mm);
}

// Static untyped.
{
  class C { static s: any; static n = 0; static set(v: any) { C.s = v; } } console.log(C.s); C.set(4); console.log(C.s, C.n); C.s = "x"; console.log(C.s);
}

// Const kind.
{
  type S = { kind: "a"; n: number } | { kind: "b"; s: string }; function f(x: S) { const { kind } = x; if (kind === "a") return x.n; return x.s; } console.log(f({ kind: "a", n: 1 }), f({ kind: "b", s: "q" }));
}

// Json parts.
{
  const { parse, stringify } = JSON; console.log(parse("[1,2]"), stringify({ a: 1 })); const J = JSON; console.log(J.stringify([1]));
}

// Switch true.
{
  function f(n: unknown) { switch (true) { case typeof n === "string": return "s" + n.length; case typeof n === "number" && n > 10: return "big"; case Array.isArray(n): return "arr"; default: return "other"; } } console.log(f("ab"), f(11), f([1]), f(1), f(null));
  function g(n: number) { switch (true) { case n > 10: return "a"; case n > 5: return "b"; } return "c"; } console.log(g(11), g(6), g(1));
}

// Untyped map.
{
  const m = new Map(); m.set("a", 1); m.set(2, [3]); console.log(m, m.get("a") + 1, m.get("zz")); const s = new Set(); s.add(1); s.add("b"); console.log(s, s.has("b")); for (const [k, v] of m) console.log(k, v); const w = new WeakMap(); const o = {}; w.set(o, 1); console.log(w.get(o));
}

// Delete generic.
{
  function omit<T extends Record<string, any>>(o: T, k: string) { const r = { ...o }; delete r[k]; return r; } console.log(omit({ a: 1, b: 2 }, "a")); const q: any = { x: 1, y: 2 }; delete q.x; delete q["y"]; console.log(q); interface P { a?: number; b: string } const p: P = { a: 1, b: "c" }; delete p.a; console.log(p, "a" in p);
}

// Keyof literal.
{
  function get<T, K extends keyof T>(o: T, k: K): T[K] { return o[k]; } function names<T>(o: T, ks: (keyof T)[]) { return ks.map((k) => o[k]); } function one<T>(o: T, k: keyof T) { return o[k]; } const o = { a: 1, b: "x" }; console.log(get(o, "a"), names(o, ["a", "b"]), one(o, "b"));
}

// Json values.
{
  const J = JSON.stringify; console.log(J({ a: 1 }), J([1], null, 2), [{ a: 1 }, 2].map((x) => J(x)));
  const { parse, stringify } = JSON; console.log(parse("[1]").length, stringify("a"));
  console.log(['{"a":1}', "2"].map((s) => JSON.parse(s)), ["1", "2"].map(Number), [1, 2].map(String));
  const ser: { s: (v: any) => string } = { s: JSON.stringify }; console.log(ser.s([1]));
}

// Unions iterate.
{
  function f(v: Set<number> | number[] | string[]) { const o: (string | number)[] = []; for (const x of v) o.push(x); return o; } console.log(f([1]), f(["a"]), f(new Set([4])));
  function g(v: string | string[]) { let s = 0; for (const x of v) s += x.length; return s; } console.log(g("abc"), g(["ab", "c"]));
  function h(v: Map<string, number> | [string, number][]) { for (const [k, n] of v) console.log(k, n + 1); } h(new Map([["a", 1]])); h([["b", 2]]);
}

// Nested lists.
{
  const g2 = [[], [], [1, 2], []]; g2[0].push(5); console.log(g2); const m = [[], ["a"]] as string[][]; console.log(m); const o = { a: [[], [1]] }; console.log(o.a[1][0]);
}

// Rest.
{
  const [a, ...r] = "abc"; console.log(a, r); const ro: readonly string[] = ["x", "y"]; const [, ...r2] = ro; r2.push("z"); console.log(r2, ro); const o3: any = { p: 1, q: { z: 1 } }; const { p, ...o4 } = o3; o4.n = 1; console.log(o4, o3);
}

// Class fields.
{
  class C { list; n = 1; static s: any; constructor(xs: number[]) { this.list = xs; C.s = xs.length; } sum() { return this.list.reduce((a, b) => a + b, 0) + this.n; } } const c = new C([1, 2]); console.log(c.sum(), C.s, c);
  class D { y = this.x2(); z = () => this.w + 1; w = 2; x2() { return 9; } v = this.w * 2; } const d = new D(); console.log(d.y, d.z(), d.v);
}

// Frozen.
{
  const F = Object.freeze({ a: { b: 1 }, l: [1] }); console.log(Object.isFrozen(F), Object.isFrozen(F.a), Object.isSealed(F), Object.isExtensible(F), Object.isFrozen({}), Object.isFrozen(1), Object.isExtensible([]), Object.isFrozen(Object.preventExtensions({})), Object.isSealed(Object.seal([1])), Object.isFrozen(Object.seal([1])));
  function deepFreeze<T>(o: T): T { Object.freeze(o); if (o && typeof o === "object") for (const v of Object.values(o)) if (typeof v === "object" && v !== null && !Object.isFrozen(v)) deepFreeze(v); return o; } const df = deepFreeze({ a: { b: [1, { c: 2 }] } }); console.log(Object.isFrozen(df.a.b), Object.isFrozen(df.a.b[1]), ({} instanceof Object));
}

// Any class.
{
  class C { v = 1; } const c: any = new C(); c.w = 2; console.log(c.w, Object.keys(c), c);
}

// Record nested.
{
  const r: Record<string, any> = {}; r.a = [1]; r.a.push("x"); r.b = { z: 1 }; r.b.y = 2; console.log(r);
}

// Param any to typed.
{
  function total(o: Record<string, number>) { let t = 0; for (const k in o) t += o[k]; o.sum = t; return t; } const v: any = { a: 1, b: 2 }; console.log(total(v), v.sum);
}
