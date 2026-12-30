// Objects and arrays used as records and as arrays of more types: the same object, seen both ways.

// Param any.
{
  interface P { x: number; y?: string } const p: P = { x: 1 }; function set(o: Record<string, any>, k: string, v: any) { o[k] = v; } set(p, "x", 5); set(p, "y", "s"); console.log(p.x, p.y);
}

// Cast any.
{
  const p = { x: 1, s: "a" }; (p as Record<string, any>)["x"] = 9; (p as Record<string, any>).s += "b"; console.log(p.x, p.s, p);
}

// Cast unknown.
{
  class C { n = 1; inc() { this.n++; } } const c = new C(); const r = c as unknown as Record<string, unknown>; r["n"] = 5; c.inc(); console.log(c.n, r["n"], Object.keys(r), "n" in r);
}

// Merge.
{
  function merge(t: Record<string, any>, s: Record<string, any>) { for (const k in s) { if (s[k] && typeof s[k] === "object" && typeof t[k] === "object") merge(t[k], s[k]); else t[k] = s[k]; } return t; } const base = { a: 1, n: { b: 2, c: 3 } }; merge(base, { a: 5, n: { c: 9 } }); console.log(base.a, base.n.c, base);
}

// Identity.
{
  const o = { a: 1 }; const f = (r: Record<string, any>) => r; console.log(f(o) === (o as any)); const m = new Map<any, number>(); m.set(o, 1); console.log(m.get(f(o)));
}

// Typed string.
{
  const st = { a: "1", b: "2" }; const r: Record<string, string> = st; r.a = "9"; r["c"] = "n"; console.log(st.a, st, Object.keys(r).length); st.b = "z"; console.log(r.b);
}

// Typed number.
{
  const st = { a: 1, b: 2 }; const r: Record<string, number> = st; r.a += 9; for (const k of Object.keys(r)) r[k] *= 2; console.log(st.a, st.b, r);
}

// Via any.
{
  const d: any = { a: 1 }; const r: Record<string, number> = d; r.b = 2; console.log(d.b, r === d, Object.entries(r));
}

// Number dict as any.
{
  const r: Record<string, number> = { a: 1 }; const u: Record<string, any> = r; u.b = 2; console.log(r.b, u === r, r); const w: Record<string, unknown> = r; w["c"] = 3; console.log(r.c, Object.values(w));
}

// Json parse.
{
  const r = JSON.parse('{"a":{"b":1}}') as Record<string, any>; r.a.b = 4; const q = r.a as Record<string, number>; q.c = 7; console.log(JSON.stringify(r), r.a.c);
}

// Delete has.
{
  const o = { a: 1, b: 2 } as { a: number; b?: number }; const r = o as Record<string, any>; delete r.b; console.log("b" in o, "b" in r, Object.keys(o), o.b); r.z = 1; console.log(Object.keys(o).join());
}

// Getter.
{
  class G { private _v = 1; get v() { return this._v; } set v(x: number) { this._v = x * 2; } } const g = new G(); const r = g as unknown as Record<string, any>; r.v = 4; console.log(r.v, g.v);
}

// Spread and rest.
{
  const o = { a: 1, b: "x" }; const r: Record<string, any> = o; const { a, ...rest } = r; console.log(a, rest, { ...r, c: 1 }, Object.assign({}, r), Object.assign(r, { a: 7 }), o.a);
}

// This as record.
{
  class S { a = 1; b = "x"; set(k: string, v: unknown) { (this as Record<string, unknown>)[k] = v; return this; } patch(p: Partial<S>) { for (const [k, v] of Object.entries(p)) (this as any)[k] = v; } } const s = new S().set("a", 5); s.patch({ b: "q" }); console.log(s.a, s.b);
}

// Nullable.
{
  function f(r?: Record<string, any> | null) { if (r) r.hit = true; return r; } const o: { hit?: boolean; n: number } = { n: 1 }; f(o); console.log(o.hit, f(null), f());
}

// Nested values.
{
  const o = { list: [1, 2], m: { k: 1 } }; const r: Record<string, any> = o; r.list.push(3); r.m.k = 2; console.log(o.list, o.m.k, r.list === o.list);
}

// Array of records.
{
  const rows = [{ id: 1, n: "a" }, { id: 2, n: "b" }]; function mark(xs: Record<string, any>[]) { for (const x of xs) x.n = x.n + "!"; return xs; } mark(rows); console.log(rows, mark(rows)[0] === rows[0]);
}

// For in write.
{
  const cfg = { a: 1, b: 2 }; const r: { [k: string]: number } = cfg; for (const k in r) r[k]++; console.log(cfg.a, cfg.b);
}

// Class instances.
{
  class U { name = "u"; hi() { return "hi " + this.name; } } const r: Record<string, any> = new U(); r.name = "z"; console.log(r.hi(), r.name, r instanceof U, r);
}

// Symbols and functions.
{
  const o = { run() { return this.n; }, n: 3 }; const r: Record<string, any> = o; r.n = 8; console.log(o.run(), r.run());
}

// Any as any array.
{
  const n = [1, 2]; const a: any = n; (a as any[]).push(3); console.log(n.length, n); function f(xs: any) { (xs as any[]).push(9); } f(n); console.log(n);
}

// IsArray push.
{
  const n = [1, 2]; function push(xs: any) { if (Array.isArray(xs)) xs.push(1); } push(n); console.log(n); function g(xs: unknown) { if (Array.isArray(xs)) { xs.push(7); xs[0] = 8; } } g(n); console.log(n);
}

// Object prop array.
{
  const o = { list: [1, 2] }; const a: any = o; const l: any[] = a.list; l.push(3); console.log(o.list); const u: unknown[] = a.list; console.log(u.length, u === (o.list as any)); const m: (number | string)[] = a.list; m[0] = 5; console.log(o.list);
}

// Sort any.
{
  const n = [3, 1, 2]; const a: any = n; (a as any[]).sort(); (a as number[]).reverse(); console.log(n);
}

// Record of arrays.
{
  const r: Record<string, number[]> = { a: [1] }; const x: Record<string, any> = r; x.a.push(2); x.b = [5]; r.b.push(6); console.log(r, x.b); const y: Record<string, any[]> = r; y.a.push(4); console.log(r.a, y.a.length);
}

// Json record arrays.
{
  const r = JSON.parse('{"a":[1,2],"b":[[1],[2]]}') as Record<string, any>; (r.a as number[]).push(3); const b: number[][] = r.b; b[0].push(9); console.log(JSON.stringify(r)); const t = JSON.parse('{"a":[1]}') as Record<string, number[]>; t.a.push(2); t["a"].push(3); console.log(t.a, JSON.stringify(t));
}

// Callback param.
{
  interface Row { id: number; name: string } const rows: Row[] = [{ id: 1, name: "a" }]; function each(xs: Row[], f: (r: Record<string, any>) => void) { for (const x of xs) f(x); } each(rows, (r) => { r.name = "z"; r.extra = 1; }); console.log(rows[0].name, (rows[0] as any).extra);
}

// Map of records.
{
  const m = new Map<string, Record<string, any>>(); const o = { a: 1 }; m.set("x", o); m.get("x")!.a = 5; console.log(o.a, m.get("x") === o); const s = new Set<Record<string, any>>([o]); console.log(s.has(o));
}

// Return as record.
{
  class Cfg { a = 1; b = [1, 2]; toRecord(): Record<string, any> { return this; } } const c = new Cfg(); const r = c.toRecord(); r.b.push(3); r.a++; console.log(c.a, c.b, Object.entries(r));
}

// Union with string.
{
  function f(x: string | Record<string, any>) { if (typeof x === "string") return x.length; x.seen = true; return Object.keys(x).length; } const o: { a: number; seen?: boolean } = { a: 1 }; console.log(f("abc"), f(o), o.seen);
}

// Union with array.
{
  function f(x: Record<string, any> | any[]) { if (Array.isArray(x)) { x.push(1); return x.length; } x.n = 1; return Object.keys(x).length; } const a = [1]; const o: { n?: number } = {}; console.log(f(a), f(o), a, o.n);
}

// Generic record.
{
  function set<T extends Record<string, any>>(o: T, k: keyof T, v: any) { o[k] = v; return o; } const o = { a: 1, b: "x" }; console.log(set(o, "a", 2) === o, o.a); function upd<T extends object>(o: T, p: Partial<T>) { Object.assign(o as Record<string, any>, p); } upd(o, { b: "y" }); console.log(o.b);
}

// Record in interface.
{
  interface Opt { style?: Record<string, string | number>; data: Record<string, unknown> } const style = { color: "red", width: 1 }; const opt: Opt = { style, data: { x: 1 } }; opt.style!.width = 2; console.log(style.width, opt.style === (style as any)); const d = opt.data; d.y = [1]; console.log(opt);
}

// Deep set.
{
  function setPath(o: Record<string, any>, path: string, v: unknown) { const ks = path.split("."); let c = o; for (let i = 0; i < ks.length - 1; i++) { if (!(ks[i] in c)) c[ks[i]] = {}; c = c[ks[i]]; } c[ks[ks.length - 1]] = v; } const o = { a: { b: 1 } }; setPath(o, "a.b", 2); setPath(o, "a.c.d", 3); console.log(o.a.b, JSON.stringify(o));
}

// Clone.
{
  function clone<T>(x: T): T { if (x === null || typeof x !== "object") return x; if (Array.isArray(x)) return x.map((y) => clone(y)) as unknown as T; const o: Record<string, any> = {}; for (const [k, v] of Object.entries(x as Record<string, any>)) o[k] = clone(v); return o as T; } const a = { n: 1, l: [1, { z: 2 }], o: { p: "q" } }; const b = clone(a); b.o.p = "r"; b.l.push(4 as any); b.n++; console.log(a, b, b.n + 1, b.o.p.length);
}

// Group by.
{
  const xs = [{ t: "a", n: 1 }, { t: "b", n: 2 }, { t: "a", n: 3 }]; const g = xs.reduce((acc, x) => { (acc[x.t] ||= []).push(x); return acc; }, {} as Record<string, typeof xs>); g.a[0].n = 9; console.log(xs[0].n, Object.keys(g), g.a.length, g.zz);
}

// Index write number values.
{
  const counts: Record<string, number> = {}; for (const w of "a b a".split(" ")) counts[w] = (counts[w] ?? 0) + 1; const view: Record<string, unknown> = counts; view.a = 10; console.log(counts.a + 1, view); for (const [k, v] of Object.entries(counts)) console.log(k, v.toFixed(1));
}

// Records equal and in set.
{
  const a = { x: 1 }; const b: Record<string, number> = a; const seen = new WeakSet<object>(); seen.add(a); console.log(seen.has(b), a === b, b === a, a == b, [a].includes(b as any), [b].indexOf(a));
}

// Extends record.
{
  interface Props extends Record<string, any> { id: string } const p: Props = { id: "a", z: 1 }; p.w = 2; const r: Record<string, any> = p; r.id = "b"; console.log(p.id, p.z, p.w, Object.keys(r));
}

// Class field record.
{
  class Store { state: Record<string, any>; constructor(init: Record<string, any>) { this.state = init; } set(k: string, v: any) { this.state[k] = v; } } const init = { n: 1 }; const s = new Store(init); s.set("n", 2); s.set("m", 3); console.log(init.n, init, s.state === init);
}

// Functions in records.
{
  const hs: Record<string, (x: number) => number> = { dbl: (x) => x * 2 }; const any: Record<string, any> = hs; any.inc = (x: number) => x + 1; console.log(hs.inc(1), any.dbl(4), hs["dbl"](2)); const o = { neg: (x: number) => -x }; const h2: Record<string, (x: number) => number> = o; h2.sq = (x) => x * x; console.log(h2.neg(3), h2.sq(3), Object.keys(o));
}

// Frozen iteration order.
{
  const o = { b: 1, a: 2, 2: "x", 1: "y" }; const r: Record<string, any> = o; console.log(Object.keys(r), JSON.stringify(r), Object.values(r)); for (const k in r) console.log(k); r[0] = "z"; console.log(Object.keys(o));
}

// Optional chaining.
{
  const r: Record<string, any> | undefined = { a: { b: 1 } } as { a: { b: number } }; console.log(r?.a?.b, r?.zz?.b, r!["a"]["b"]); r.a.b += 5; r.n ??= 3; r.n &&= 4; r.a.b++; console.log(r); delete r.a; console.log(r);
}

// A.
{
  const o = { neg: (x: number) => -x }; const h2: Record<string, any> = o; h2.sq = 1; console.log(Object.keys(o), o, h2.sq);
}

// B.
{
  const o = { neg: (x: number) => -x }; const h2: Record<string, (x: number) => number> = o; h2.sq = (x) => x; console.log(Object.keys(h2), h2, Object.keys(o));
}

// C.
{
  const o = { neg: "a" }; const h2: Record<string, string> = o; h2.sq = "x"; console.log(Object.keys(h2), h2, Object.keys(o));
}

// D.
{
  const o = { neg: (x: number) => -x }; const h2: Record<string, any> = o; h2.sq = (x: number) => x; console.log(Object.keys(h2), h2, Object.keys(o));
}

// Handlers.
{
  type H = (e: { k: string }) => void; const log: string[] = []; const base = { a: (e: { k: string }) => { log.push("a" + e.k); } }; const all: Record<string, H> = base; all.b = (e) => log.push("b" + e.k); for (const [n, f] of Object.entries(all)) f({ k: n }); console.log(log, all.a === base.a, "b" in all, all.zz === undefined); delete all.a; console.log(Object.keys(base));
}

// Optional functions.
{
  const hs: Record<string, ((x: number) => number) | undefined> = {}; hs.f = (x) => x + 1; const any: any = hs; any.g = (x: number) => x * 3; console.log(hs.f?.(1), hs.g?.(2), hs.h?.(3)); const f = hs.f; hs.f = undefined; console.log(f!(3), Object.keys(hs));
}

// Class methods of handlers.
{
  class A { n = 1; on = { click: () => { this.n++; } }; } const a = new A(); const on: Record<string, () => void> = a.on; on.click(); on["click"](); on.x = () => { a.n = 100; }; Object.values(a.on).forEach((f) => f()); console.log(a.n);
}

// Extends pick.
{
  interface A { x: number; y: string } interface B extends Pick<A, "x"> { z: number } const b: B = { x: 1, z: 2 }; console.log(b); interface C extends Omit<A, "x"> { w: boolean } const c: C = { y: "q", w: true }; console.log(c.y, c); interface D extends Partial<A> { k: 1 } const d: D = { k: 1 }; console.log(d.x, d);
}

// Extends keyed record.
{
  interface E extends Record<"a" | "b", number> { c: string } const e: E = { a: 1, b: 2, c: "x" }; console.log(e.a + e.b, e); type T = { p: number }; interface F extends T { q: number } const f: F = { p: 1, q: 2 }; console.log(f);
}

// Extends record any.
{
  interface G extends Record<string, unknown> { id: number } function f(g: G) { g.more = [1]; return g.other; } const g: G = { id: 1, other: "o" }; console.log(f(g), g.id, g); class H implements Record<string, any> { [k: string]: any; a = 1; } const h = new H(); h.zz = 3; console.log(h.a, h.zz, h);
}

// Keys after record write.
{
  const o = { neg: (x: number) => -x }; const h2: Record<string, (x: number) => number> = o; h2.sq = (x) => x * x; console.log(Object.keys(o));
}

// Keys after record write number.
{
  const o = { a: 1 }; const h2: Record<string, number> = o; h2.sq = 2; console.log(Object.keys(o));
}
