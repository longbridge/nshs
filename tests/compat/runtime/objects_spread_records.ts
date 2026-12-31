// Spreads of records, and of values of a union with one: the properties they have, in order.

// A record or nothing.
{
  const init: { headers?: Record<string, string> } = {}; console.log({ b: "2", ...(init.headers ?? {}) });
  const init2: { headers?: Record<string, string> } = {headers:{z:"1",b:"9"}}; console.log({ b: "2", ...(init2.headers ?? {}) }, Object.keys({ ...(init2.headers ?? {}), b: "2", a: "1" }));
}

// Assertions.
{
  const x: unknown = { b: "1", c: "3" };
  const o = { ...(x as Record<string, string>), b: "2" }; console.log(o, o.b, Object.keys(o));
  const y: any = { b: "1", c: "3" };
  const p = { a: "0", ...(y as Record<string, string>), b: "2" }; console.log(p, JSON.stringify(p));
}

// Of a class, a record or an iterable.
{
  class H { constructor(public q: string) {} f() { return 1; } }
  interface Init { headers?: H | Record<string, string> | Iterable<[string, string]>; method?: string }
  function f(init: Init) { return { ...init.headers, a: "1" }; }
  function g(init: Init) { const r = { b: 5, ...init.headers, a: "1" }; return r; }
  console.log(f({}), f({ headers: { b: "2", a: "x" } }), f({ headers: [["a", "b"]] }), f({ headers: new H("z") }));
  console.log(g({}), g({ headers: { b: "2", a: "x" } }), g({ headers: [["a", "b"]] }), g({ headers: new H("z") }), f({}).a);
  function k(init: Init): Init { return { ...init, headers: { ...init.headers, a: "1" } as Record<string, string> }; }
  console.log(k({ method: "GET", headers: { c: "d" } }));
}

// Two records.
{
  const r: Record<string, number> = { a: 1, b: 2 }, r2: Record<string, string> = { b: "x", c: "y" };
  console.log({ ...r, ...r2 }, { ...r2, ...r }, JSON.stringify({ ...r, ...r }));
  const m = { ...r, ...r2 }; for (const k in m) { const v = m[k]; console.log(k, typeof v === "number" ? v + 1 : v.length); }
}

// With named properties.
{
  const rec: Record<string, number> = { b: 2, a: 5 };
  const o1 = { a: 1, ...rec } as Record<string, number>; console.log(o1, o1.a);
  const o2: Record<string, number> = { a: 1, ...rec }; console.log(o2);
  const o3 = { a: 1, ...rec }; console.log(o3, o3.a + 1);
  const o4 = { ...rec, a: 1, s: "x" }; console.log(o4, o4.s.length, o4.a.toFixed(1));
}

// Mapped types.
{
  type M = { [K in "a" | "b"]: number }; const m: M = { a: 1, b: 2 }; console.log({ ...m, c: 3 }, { c: 3, ...m, a: 9 });
  type P = { [K in "a" | "b"]?: number }; const p: P = { b: 2 }; console.log({ ...p, c: 3 }, { a: 7, b: 8, ...p });
  const pr: Partial<Record<string, number>> = { z: 1 }; console.log({ ...pr, y: 2 }, { y: 1, ...pr });
  const pk: Partial<Record<"x" | "y", number>> = { x: 1 }; console.log({ y: 2, ...pk });
}

// Expected types.
{
  function f(o: { x: number; [k: string]: number }) { console.log(o, Object.keys(o)); } const rec: Record<string, number> = { q: 1 };
  f({ ...rec, x: 5 }); f({ x: 5, ...rec });
  function g(o: Record<string, number>) { console.log(o); } const x = 3; g({ ...rec, x }); g({ x, ...rec });
  function h(o: { x: number; q?: number }) { console.log(o, o.q); } h({ ...rec, x });
}

// Optional properties of an interface.
{
  interface RequestInit2 { method?: string; headers?: Record<string, string> | [string, string][]; body?: string }
  function req(url: string, init: RequestInit2 = {}) { const all: RequestInit2 = { method: "GET", ...init, headers: { accept: "json", ...(init.headers as Record<string, string> | undefined) } }; console.log(url, all, JSON.stringify(all)); }
  req("a"); req("b", { method: "POST", headers: { accept: "x", b: "y" }, body: "z" }); req("c", { headers: undefined });
}

// Narrowed unions.
{
  const u: string | Record<string, number> = Math.random() < 2 ? { a: 1 } : "x"; if (typeof u !== "string") console.log({ ...u, b: 2 });
  const v: Record<string, number> | null = Math.random() < 2 ? { a: 1 } : null; console.log({ ...v, b: 2 }, { b: 0, ...v });
  const n: Record<string, number> | null = Math.random() < 2 ? null : { a: 1 }; console.log({ ...n, b: 2 }, { b: 0, ...n }, { ...n });
}

// Records of functions and objects.
{
  const base: Record<string, () => string> = { hi: () => "hi" }; const all = { ...base, yo: () => "yo" }; console.log(all.yo(), Object.keys(all));
  const t: { [k: string]: { n: number } } = { a: { n: 1 } }; const t2 = { ...t, b: { n: 2 } }; console.log(t2, t2.b.n); for (const [k, v] of Object.entries(t2)) console.log(k, v.n);
}

// Undefined values.
{
  const env: Record<string, string | undefined> = { A: "1", B: undefined }; const e2 = { ...env, C: "3" }; console.log(e2, Object.keys(e2), "B" in e2); const e3: Record<string, string | undefined> = { C: "0", ...env }; console.log(e3);
}

// Conditions.
{
  const c = Math.random() < 2; const rec: Record<string, number> = { a: 1 };
  console.log({ ...(c ? rec : {}), b: 1 }, { ...(c ? rec : undefined), b: 1 }, { ...(c && rec), b: 1 }, { b: 1, ...(!c && rec) }, { b: 1, ...(c ? { a: 2 } : rec) }, { b: 1, ...(c ? rec : { z: 2 }) });
}

// Copies.
{
  const rec: Record<string, number> = { a: 1 }; const o = { ...rec }; o.b = 2; console.log(o, rec); const [p, q] = [{ ...rec, c: 1 }, { ...rec }]; console.log(p, q);
  const s = { data: { ...rec, d: 1 }, list: [{ ...rec }, { ...rec, e: 5 }] }; console.log(s, JSON.stringify(s));
}

// Records of keys.
{
  const n: Record<number, string> = { 1: "a", 5: "b" }; console.log({ ...n, 3: "c" }, { z: 1, ...n });
  type K = "a" | "b"; const k: Record<K, number> = { a: 1, b: 2 }; console.log({ ...k, a: 3 }); const f = (r: Record<K, number>, key: K, v: number): Record<K, number> => ({ ...r, [key]: v }); console.log(f(k, "b", 9));
}

// Values of other types than declared.
{
  const src: unknown = { m: 1, a: "s" }; console.log({ a: 1, ...(src as object) }); console.log(JSON.stringify({ a: 1, ...(src as object), b: 2 }));
}

// Any written after.
{
  const rec: Record<string, number> = { a: 1 }; const o: any = { ...rec, b: 2 }; o.s = "x"; console.log(o);
}

// Unknown as a record.
{
  const rec: Record<string, number> = { a: 1 }; const o: unknown = { ...rec, b: 2 }; (o as Record<string, number>).c = 3; console.log(o); const p = o as Record<string, number>; p.d = 4; console.log(o, p.a + p.d);
}

// Unknown values.
{
  type V = { r: Record<string, number> } | { s: string }; const e: Record<string, unknown> = { a: 1, s: "x", l: [1] }; const o = { ...e, k: "v" }; console.log(o, o.k.length); const f: { [k: string]: unknown } = { k: 1, ...e }; console.log(f);
}

// A record or an object.
{
  const h: Record<string, string> | { a: number } = Math.random() < 2 ? { x: "1" } : { a: 1 }; const o = { ...h, z: 1 }; console.log(o, o.z + 1);
}

// In unions, arrays and maps.
{
  const rec: Record<string, number> = { a: 1 }; type U = { k: "x"; v: Record<string, number> } | { k: "y" }; const u: U = { k: "x", v: { ...rec, q: 2 } }; console.log(u); const l: Record<string, number>[] = [{ ...rec, q: 2 }, { ...rec }]; console.log(l); const m = new Map<string, Record<string, number>>([["a", { ...rec, z: 1 }]]); console.log(m);
}

// Objects of more precise types.
{
  interface Style { color?: string; width?: number } const st: Record<string, Style> = { a: { color: "r" } }; const all = { ...st, b: { width: 1 } }; console.log(all, all.b.width + 1);
}

// A value of another type.
{
  const s: Record<string, string> = { b: "s", z: "q" }; const o = { b: 5, a: 1, ...s }; console.log(o, Object.keys(o), typeof (o as any).b, o.a + 1, JSON.stringify({ b: 5, ...s, m: { ...s } })); console.log([{ b: 5, ...s }, { b: 6, a: 1, ...s }]);
}

// Headers.
{
  class Headers3 { #m: Record<string, string> = {}; ok = true; set(k: string, v: string) { this.#m[k] = v; } } type HI = [string, string][] | Record<string, string> | Headers3;
  interface RI { method?: string; headers?: HI; body?: string | null; signal?: object } function fetch2(u: string, i?: RI) { console.log(u, JSON.stringify(i), i?.headers instanceof Headers3, Array.isArray(i?.headers)); }
  function post(u: string, i: RI = {}) { fetch2(u, { method: "POST", ...i, headers: { "content-type": "json", ...(i.headers as Record<string, string>) } }); }
  post("a"); post("b", { headers: { x: "y" }, body: null }); 
  const h: HI = { ...(Math.random() < 2 ? { a: "1" } : {}), b: "2" }; console.log(h); const rs: Record<string, string> = { z: "1" }; const h2: HI = { ...rs }; const h3: HI = { ...rs, q: "w" }; console.log(h2, h3);
}

// Utility types.
{
  type Opt = { [K in "a" | "b" | "c"]?: string }; type RO = Readonly<Record<string, number>>; const o: Opt = { b: "1" }; const r: RO = { x: 1 }; console.log({ ...o, ...r }, { ...r, ...o }, { z: 0, ...o, ...r, y: 1 }); type P2 = Pick<Record<string, number>, "a" | "b">; const p: P2 = { a: 1, b: 2 }; console.log({ ...p, c: 1 }); type O2 = Omit<Record<string, number>, "a">; const q: O2 = { z: 1 }; console.log({ ...q, k: 2 }); const rq: Required<Record<string, number>> = { z: 1 }; console.log({ ...rq });
}

// Arrays, maps and functions.
{
  const s = "hé"; const arr = [1, "b"]; console.log({ ...arr }, { a: 1, ...arr }, { ...(arr as unknown as Record<string, unknown>), z: 1 }); const m = new Map([["a", 1]]); console.log({ ...m, a: 1 }, { ...(new Set([1]) as unknown as Record<string, number>) }); const fn = Object.assign(() => 1, { tag: "t" }); console.log({ ...fn }, { ...(fn as unknown as Record<string, string>), b: "c" });
}

// Symbol keys.
{
  const k1 = Symbol("k1"); const r: Record<string | symbol, number> = { a: 1, [k1]: 2 }; const c = { ...r, b: 3 }; console.log(c, (c as any)[k1]); const d = { ...r }; console.log(d, d[k1]); const e: Record<string, unknown> = { ...(r as Record<string, unknown>), z: 1 }; console.log(e);
}

// Conditions of other types.
{
  const n: number = 5; const st: string = Math.random() < 2 ? "" : "a"; const rec: Record<string, number> = { a: 1 }; console.log({ ...(n > 3 && rec), z: 1 }, { ...(n && rec) }, { ...(st && { q: 1 }), z: 1 }, { ...(n > 9 && rec) }, { z: 1, ...(n > 9 ? { w: 1 } : rec) }); const cls = { base: true, ...(n > 3 && { big: true }), ...(n > 9 && rec) }; console.log(cls);
}

// Dictionaries of several types.
{
  const conf: { [k: string]: string | number | boolean } = { a: 1, b: true }; const user: Partial<Record<string, string>> = { a: "x" }; const full = { ...conf, ...user, extra: "1" }; console.log(full, full.extra.length); const m: Record<string, string | number | boolean | undefined> = { ...conf, ...user }; console.log(m); const nested: Record<string, Record<string, number>> = { a: { x: 1 } }; const nn = { ...nested, a: { ...nested.a, y: 2 }, b: { ...nested.b, z: 3 } }; console.log(nn, nn.b.z + 1);
}

// Environment.
{
  const e: NodeEnv = { PATH: "/bin", X: undefined }; type NodeEnv = { [k: string]: string | undefined }; function run(o: { env?: NodeEnv; cwd?: string }) { console.log(o, Object.entries(o.env ?? {}).filter(([, v]) => v !== undefined).length); } run({ env: { ...e, FOO: "1" } }); run({ cwd: ".", ...{ env: { ...e } } });
}

// Order.
{
  const a: Record<string, number> = { x: 1, y: 2 }, b: Record<string, number> = { y: 3, w: 4 }; const o = { n: "n", ...a, m: 1, ...b, y: 9 }; console.log(o, Object.keys(o)); const q = { ...a, ...b, k: "s" }; console.log(q, JSON.stringify(q)); const z = { ...b, ...a, ...b, ...{ k: "t", x: 5 } }; console.log(z);
}

// A class or a record.
{
  class Box { constructor(public v: number, private s = "p", protected t = 1) {} get dbl() { return this.v * 2; } show() { return this.s; } } const rec: Record<string, number> = { v: 7, u: 1 }; const u: Box | Record<string, number> = Math.random() < 2 ? new Box(1) : rec; const o = { ...u, id: 1 }; console.log(o, Object.keys(o)); const w: Record<string, unknown> = { ...new Box(2), z: 1 }; console.log(w); const f = (x: Box | Record<string, number>): Record<string, unknown> => ({ z: 0, ...x }); console.log(f(rec), f(new Box(3)));
}

// Interfaces with an index signature.
{
  interface Named extends Record<string, unknown> { name: string } const n: Named = { name: "a", k: 1 }; const c = { ...n, z: 2 }; console.log(c, c.name.length); const d: Named = { ...n, name: "b", j: 3 }; console.log(d, d["k"], d.j); const r: Record<string, unknown> = { q: 1 }; const e: Named = { ...r, name: "c" }; console.log(e, e.q);
}

// Of calls.
{
  const m = new Map<string, Record<string, number>>(); m.set("a", { x: 1 }); m.set("a", { ...m.get("a"), y: 2 }); m.set("b", { ...m.get("b"), z: 3 }); console.log(m); const o = { ...m.get("a"), t: "s" }, p = { t: "s", ...m.get("zz") }; console.log(o, p, o.t.length); const e = Object.fromEntries([["q", 1], ["r", 2]]); console.log({ ...e, s: 3 }, { ...Object.fromEntries(new Map([["k", "v"]])), n: 1 });
}

// Optional chains.
{
  type Attrs = { [name: string]: string | number | undefined }; interface Props { id?: string; style?: Attrs; attrs?: Attrs } function mergeP(a: Props, b?: Props): Props { return { ...a, ...b, style: { ...a.style, ...b?.style }, attrs: { ...(a.attrs || {}), ...(b && b.attrs) } }; } console.log(mergeP({ id: "x", style: { w: 1 } }, { style: { h: "2", w: 3 }, attrs: { q: undefined } }), mergeP({}));
}

// Parsed.
{
  const j: unknown = JSON.parse('{"a":1,"l":[1,2],"o":{"z":null}}'); const o = { ...(j as Record<string, unknown>), added: true }; console.log(o, JSON.stringify(o), o.added); const p = { ...(JSON.parse('{"a":1}') as { a: number }), b: 2 }; console.log(p, p.a + p.b); const q = { ...JSON.parse('{"a":1}'), b: 2 }; console.log(q, q.a); const s: { a: number; b: string } = { ...JSON.parse('{"a":1}'), b: "2" }; console.log(s);
}

// Enums.
{
  enum E { A = "a", B = "b" } const m: Record<E, number> = { [E.A]: 1, [E.B]: 2 }; console.log({ ...m, [E.B]: 5 }, { ...m, c: "x" }); const pm: Partial<Record<E, string[]>> = { [E.A]: ["q"] }; const pn: Partial<Record<E, string[]>> = { ...pm, [E.B]: [...(pm[E.B] ?? []), "w"] }; console.log(pn); const ks: Record<string, string[]> = {}; const k2 = { ...ks, l: [1] }; console.log(k2.l[0] + 1);
}

// Numeric names.
{
  const o1: Record<string, number> = { b: 1, "2": 2, a: 3, "1": 4 }; console.log({ x: 0, ...o1 }, Object.keys({ x: 0, "0": 1, ...o1 }), { ...o1 }); const obj = { ...o1, q: 1 } as { q: number; [k: string]: number }; obj.z = 5; delete obj.b; console.log(obj, "a" in obj, obj.a);
}

// Keys, values, entries.
{
  const sizes: Record<string, number> = { sm: 1 }; const kinds = { a: { ...sizes, md: 2 }, b: sizes } ; console.log(kinds, kinds.a.md); const big = Object.keys({ ...sizes, k: 1 }).length + Object.values({ ...sizes, k: 1 }).length; console.log(big, Object.entries({ k: "x", ...sizes })); for (const k in { ...sizes, l: 0 }) console.log(k); const { sm, ...no } = { ...sizes, k: 2 } as any; console.log(sm, no); console.log(Object.assign({}, { ...sizes, r: 1 }, sizes));
}

// Dynamic targets.
{
  const rec: Record<string, number> = { a: 1 }; const o: any = { ...rec, b: 2 }; o.b = "x"; o.a = [1]; o.c = null; delete o.a; console.log(o); const u: unknown = { ...rec }; (u as any).s = "x"; console.log(u);
}

// Rest.
{
  const sizes: Record<string, number> = { sm: 1 }; const kinds = { a: { ...sizes, md: 2 }, b: sizes } ; console.log(kinds, kinds.a.md); const big = Object.keys({ ...sizes, k: 1 }).length + Object.values({ ...sizes, k: 1 }).length; console.log(big, Object.entries({ k: "x", ...sizes })); for (const k in { ...sizes, l: 0 }) console.log(k); const { sm, ...no } = { ...sizes, k: 2 } as any; console.log(sm, no); console.log(Object.assign({}, { ...sizes, r: 1 }, sizes)); const rr = { ...sizes, k: 2 }; const { k, ...rest } = rr; console.log(k, rest); function v(o: Record<string, number>) { let s = 0; for (const x of Object.values(o)) s += x; return s; } console.log(v(rr), v({ ...sizes, k: 5 }), Object.values(rr));
}

// Partial records.
{
  type T1 = Partial<Record<"a" | "b", number>> & { c: string }; const p: T1 = { c: "x", a: 1 }; console.log({ ...p, d: 1 }); type U = Partial<Record<string, number>> | null; const f = (u: U) => ({ z: 0, ...u }); console.log(f(null), f({ a: 1 }), f({ z: 4 }).z + 1); class K { opts: Partial<Record<string, string>> = {}; set(o: Partial<Record<string, string>>) { this.opts = { ...this.opts, ...o }; return this; } } console.log(new K().set({ a: "1" }).set({ b: "2", a: undefined }).opts);
}

// Other values.
{
  type Big = Record<string, bigint | Date | null>; const b: Big = { a: 1n, d: null }; console.log({ ...b, z: 1 }, { ...b }); const flags: Record<string, boolean> = { x: true }; const o = { on: false, ...flags, off: true }; console.log(o, !o.on, o.off && 1); const dates: Record<string, Date> = { d: new Date(0) }; const dd = { ...dates, n: new Date(5) }; console.log(dd.n.getTime(), JSON.stringify(dd));
}

// Names of built-in properties.
{
  const r: Record<string, string> = { a: "x", constructor: "c", toString: "t" as any, length: "l", __p: "q" }; const o = { ...r, name: "n" }; console.log(Object.keys(o).join(), o.name, JSON.stringify(o)); const e: Record<string, string> = {}; console.log({ ...e }, { ...e, a: 1 }, { a: 1, ...e }, { ...e, ...e });
}

// Request options.
{
  type HI = [string, string][] | Record<string, string> | Map<string, string>; interface RI { method?: string; headers?: HI; body?: string | null } function norm(h?: HI): Record<string, string> { if (!h) return {}; if (h instanceof Map) return Object.fromEntries(h); if (Array.isArray(h)) return Object.fromEntries(h); return { ...h }; } function post(u: string, i: RI = {}) { const init: RI = { method: "POST", ...i, headers: { "content-type": "json", ...norm(i.headers) } }; console.log(u, JSON.stringify(init)); } post("a"); post("b", { headers: { x: "y" }, body: null }); post("c", { method: "PUT", headers: [["a", "b"]] }); post("d", { headers: new Map([["k", "v"]]) }); const hh: HI = { ...(Math.random() < 2 ? { a: "1" } : {}), b: "2" }; console.log(hh); const rs: Record<string, string> = { z: "1" }; const h2: HI = { ...rs }; const h3: HI = { ...rs, q: "w" }; console.log(h2, h3); const i2: RI = { headers: { ...rs, "x-a": "1" } }; console.log(i2);
}

// Values of all properties.
{
  const x: object = { a: 1 }; console.log(Object.entries({ k: "x", ...x }), Object.values({ k: "x", ...x }), Object.keys({ k: "x", ...x })); const o = { k: "x", ...x }; console.log(Object.entries(o));
}

// Entries of all properties.
{
  const x: Record<string, number> = { a: 1 }; const o = { k: "x", ...x }; console.log(Object.entries(o), Object.values(o)); console.log(Object.entries({ k: "x", ...x })); console.log(Object.entries({ ...x, k: "x" }), Object.values({ ...x, k: "x" }));
}

// The type of the result.
{
  const r: Record<string, number> = { a: 1, q: 3 }; const o = { ...r, k: "x" }; type O = typeof o; const ks: (keyof O)[] = ["k"]; for (const k of ks) console.log(o[k].length); function h(o: { k: string; q?: number }) { console.log(o, o.q); } h(o); const p: O = { k: "z" }; console.log(p); const u: Partial<O> = {}; u.k = "v"; console.log(u); const again = { ...o, n: 1 }; console.log(Object.entries(again), again.k.length + again.n); const { k, ...rest } = o; console.log(k, rest); let v = { k: "1" }; v = o; console.log(v); const l = [o, { k: "plain" }]; console.log(l.map((x) => x.k), l); const pk = <T, K extends keyof T>(t: T, k: K) => t[k]; console.log(pk(o, "k").length); const js = JSON.parse(JSON.stringify(o)) as O; console.log(js); console.log(o === (o as unknown), JSON.stringify(Object.fromEntries(Object.entries(o))));
}

// Functions with properties.
{
  const fn = Object.assign((x: number) => x + 1, { tag: "t", n: 2 }); const c = { ...fn, z: 1 }; console.log(c, Object.keys(c), typeof c); const d: Record<string, unknown> = { ...fn }; console.log(d); const g = Object.assign(fn, { more: true }); console.log(g(1), g.tag, g.more); interface Fn { (x: number): number; label?: string } const f2: Fn = (x) => x; f2.label = "L"; console.log({ ...f2 });
}

// Symbols of an object.
{
  const k = Symbol("k"); const src = { [k]: 1, a: 2 }; const r: Record<string, number> = { z: 1 }; const o = { ...r, ...src, b: "s" }; console.log(o, o[k], Object.getOwnPropertySymbols(o).length); const u = { ...(src as Record<string | symbol, number>), y: 1 }; console.log(u);
}

// Nothing spread.
{
  const e: Record<string, number> = {}; const x = { ...e, ...(null as Record<string, number> | null), ...(undefined as Record<string, number> | undefined) }; console.log(x, Object.keys(x).length); function opt(h?: Record<string, string>, t?: { [k: string]: string } | null) { return { ...h, ...t }; } console.log(opt(), opt({ a: "1" }), opt(undefined, { b: "2" }), opt({ a: "1" }, { a: "3" })); const q = opt({ a: "1" }); const v: string = q["a"]; console.log(v.length, q.zz);
}

// Members of a union.
{
  type A = { t: "a"; m: Record<string, number> }; type B = { t: "b"; m: string }; const v: A | B = { t: "a", m: { x: 1 } } as A | B; const w = v.t === "a" ? { ...v, m: { ...v.m, y: 2 } } : v; console.log(w); const z: A | B = { ...v, t: "a", m: { q: 1 } }; console.log(z); const un: Record<string, number> | { list: number[] } = { list: [1] } as Record<string, number> | { list: number[] }; const m = { ...un, k: 1 }; console.log(m, "list" in m, Object.entries(m));
}

// Unknown functions.
{
  const r: Record<string, unknown> = { a: 1, f: (x: number) => x * 2, l: [1, 2] }; const o = { ...r, g: () => 5 }; console.log(o.g(), typeof (o as Record<string, unknown>).f); const p: { f?: (x: number) => number; [k: string]: unknown } = { ...r, f: (x) => x + 1 }; console.log(typeof p.f, p.f?.(1), Object.keys(p)); const h = { ...(r as unknown as { f: (x: number) => number }), z: 0 }; console.log(h.f(4), h);
}

// JSON.
{
  type Json = null | boolean | number | string | Json[] | { [k: string]: Json }; const j: { [k: string]: Json } = { a: 1, b: [null, "x"], c: { d: true } }; const k = { ...j, e: { ...(j.c as { [k: string]: Json }), f: null } }; console.log(JSON.stringify(k), k.e.f); const q: Json = { ...j, z: 1 }; console.log(JSON.stringify(q));
}

// Evaluated once.
{
  let n = 0; const get = () => { n++; return { a: n } as Record<string, number>; }; const o = { z: 1, ...get(), ...get(), w: 1 }; console.log(o, n); const p: Record<string, number> = { ...get(), ...get() }; console.log(p, n); const u = { ...(n > 0 ? get() : get()), k: "s" }; console.log(u, n); const src = { get v() { n++; return n; } }; const c = { ...src, r: "x" }; const before = n; console.log(c.v === c.v, n - before); const rr: Record<string, unknown> = { ...src, y: 1 }; console.log(typeof rr.v);
}

// Numbers as names.
{
  const a: { [k: number]: string } = { 1: "x", 0: "y" }; console.log({ ...a }, { ...a, b: 1 }, Object.keys({ b: 1, ...a })); const sparse: string[] = ["p", "q"]; const os = { ...sparse, extra: true }; console.log(os, Object.entries(os), os.extra, Object.keys(os).length); const tup: [number, string] = [1, "a"]; const ot = { ...tup, z: 0 }; console.log(ot, ot[0] + 1, ot.z);
}
