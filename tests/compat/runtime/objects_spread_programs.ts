// Object literals with spreads as programs use them: generic code, state, computed names, the order of evaluation.

// A union of objects.
{
  type A = { k: "a"; x: number } | { k: "b"; y: string } | undefined;
  function get(i: number): A { return i === 0 ? { k: "a", x: 1 } : i === 1 ? { k: "b", y: "s" } : undefined; }
  for (let i = 0; i < 3; i++) { console.log({ ...get(i), z: 1 }, { z: 1, ...get(i) }); }
}

// Type parameters.
{
  function merge<T extends object>(a: T, b: Partial<T>): T { return { ...a, ...b }; }
  console.log(merge({ a: 1, b: "x" }, { b: "y" }), merge<{ a: number; c?: boolean }>({ a: 1 }, { c: true }));
  function add<T extends object>(a: T) { return { ...a, extra: 1 }; }
  const q = add({ m: "s" }); console.log(q, q.m.length, q.extra + 1);
  function mix<A extends object, B extends object>(a: A, b: B): A & B { return { ...a, ...b }; }
  const w = mix({ a: 1 }, { b: "2" }); console.log(w, w.a + 1, w.b.length);
}

// A computed name of a record.
{
  function add<V>(a: Record<string, V>, k: string, v: V): Record<string, V> { return { ...a, [k]: v }; }
  console.log(add({ a: 1 }, "b", 2), add<string | number>({ a: "1" }, "a", 2));
}

// Reducers.
{
  interface S { items: Record<string, { n: number }>; cur?: string } const s: S = { items: { a: { n: 1 } } };
  function red(s: S, id: string): S { return { ...s, items: { ...s.items, [id]: { ...s.items[id], n: (s.items[id]?.n ?? 0) + 1 } }, cur: id }; }
  console.log(red(red(s, "a"), "b"));
  function del(s: S, id: string): S { const { [id]: _, ...rest } = s.items; return { ...s, items: rest }; } console.log(del(red(s, "b"), "a"));
}

// A computed name of an object.
{
  interface St { count: number; name: string } function set(s: St, k: string, v: string): St { return { ...s, [k]: v }; } console.log(set({ count: 1, name: "a" }, "name", "b"));
}

// The object it is.
{
  interface St { count: number; name: string } function set(s: St, k: string, v: string) { const n = { ...s, [k]: v }; return n.count + n.name.length; } console.log(set({ count: 1, name: "a" }, "name", "bc"));
}

// A key of it.
{
  interface St { count: number; name: string } function set(s: St, k: keyof St, v: string | number) { const n = { ...s, [k]: v }; return n; } const r = set({ count: 1, name: "a" }, "name", "bc"); console.log(r);
}

// Forms.
{
  interface F { values: Record<string, string>; errors: { [k: string]: string } } let st: F = { values: {}, errors: {} }; function ch(name: string, value: string) { st = { ...st, values: { ...st.values, [name]: value }, errors: { ...st.errors, [name]: "" } }; } ch("a", "1"); ch("b", "2"); console.log(st);
}

// Evaluated in order.
{
  class A { v = 1; bump() { this.v++; return { v2: this.v }; } } const a = new A(); let st = { n: 1, k: "s" }; function f() { st.n++; return { x: st.n }; } console.log({ q: st.n, ...f() }, { ...st, ...f() }, { v: a.v, ...a.bump(), w: a.v }); let i = 0; const nx = () => ++i; console.log({ a: nx(), ...{ b: nx() }, c: nx(), ...{ d: nx() } });
  const rec: Record<string, number> = { a: 1 }; function g() { rec.z = (rec.z ?? 0) + 1; return { y: rec.z }; } console.log({ ...rec, ...g() }, { ...rec, m: g() }, { m: g(), ...rec }, { m: g(), s: "", ...rec }); const d: Record<string, unknown> = { a: g(), ...rec, b: g(), ...rec, c: g() }; console.log(d);
}

// Context before a call.
{
  let s = { list: [1], n: 0 }; function next(): { n: number } { s = { list: [2], n: 5 }; return { n: s.n }; } const r = { first: next().n, ...s }; console.log(r); interface T { cb: (x: number) => string; n: number; z?: number; items: string[] } const e = (): { z?: number } => ({ z: 1 }); const t: T = { cb: (x) => x.toFixed(1), n: s.n, items: [], ...e() }; console.log(t.cb(1), t.items, t.z); const t2: T = { cb: (x) => x.toFixed(2), n: s.n, items: [1, 2].map((x) => "" + x), ...e() }; console.log(t2.cb(1), t2);
}

// Generic records.
{
  function wrap<T>(r: Record<string, T>, k: string, v: T) { return { ...r, [k]: v }; } const a = wrap({ x: 1 }, "y", 2); console.log(a, a.y, a["x"]); const b = wrap<string[]>({}, "l", ["q"]); console.log(b.l.length);
  function clone<T extends Record<string, unknown>>(t: T): T { return { ...t }; } const c = clone({ a: 1, b: "s" }); console.log(c.a + 1, c.b.length, c); const rn: Record<string, number> = { q: 1 }; console.log(clone(rn));
}

// Defaults.
{
  function defaults<T extends object>(d: T, o?: Partial<T> | null): T { return { ...d, ...(o ?? {}) }; } console.log(defaults({ a: 1, b: "x" }, { a: 2 }), defaults({ a: 1 }), defaults({ a: 1 }, null)); const rec: Record<string, number> = { a: 1 }; console.log(defaults(rec, { b: 2 }), defaults(rec));
}

// State.
{
  type St = { byId: Record<string, { id: string; done: boolean }>; order: string[] }; type Ac = { t: "add"; id: string } | { t: "toggle"; id: string } | { t: "del"; id: string } | { t: "merge"; more: Partial<St> };
  function rd(s: St, a: Ac): St { switch (a.t) { case "add": return { ...s, byId: { ...s.byId, [a.id]: { id: a.id, done: false } }, order: [...s.order, a.id] }; case "toggle": return { ...s, byId: { ...s.byId, [a.id]: { ...s.byId[a.id], done: !s.byId[a.id].done } } }; case "del": { const { [a.id]: _, ...rest } = s.byId; return { ...s, byId: rest, order: s.order.filter((x) => x !== a.id) }; } case "merge": return { ...s, ...a.more, byId: { ...s.byId, ...a.more.byId } }; } }
  let s: St = { byId: {}, order: [] }; const acts: Ac[] = [{ t: "add", id: "a" }, { t: "add", id: "b" }, { t: "toggle", id: "a" }, { t: "del", id: "b" }, { t: "merge", more: { byId: { z: { id: "z", done: true } } } }]; for (const a of acts) { s = rd(s, a); console.log(JSON.stringify(s)); }
}

// Elements.
{
  interface El { type: string; props: Record<string, unknown>; children: El[] } function h(type: string, props: Record<string, unknown> | null, ...children: El[]): El { return { type, props: { ...props, n: children.length }, children }; } console.log(JSON.stringify(h("a", { x: 1 }, h("b", null)))); function Btn(p: { label: string; size?: number; [k: string]: unknown }) { const { label, ...rest } = p; return h("btn", { ...rest, title: label }); } const extra: Record<string, unknown> = { "data-x": 1, size: 3 }; console.log(JSON.stringify(Btn({ ...extra, label: "L" })), JSON.stringify(Btn({ label: "M", ...extra })));
}

// Closures.
{
  let rec: Record<string, number> = { a: 1 }; const fs = [() => ({ ...rec, k: 1 }), () => ({ k: 1, ...rec })]; rec = { ...rec, b: 2 }; for (const f of fs) console.log(f(), f().k); const add = (n: string) => { rec = { ...rec, [n]: (rec[n] ?? 0) + 1 }; }; add("a"); add("z"); console.log(rec); const { a, ...others } = { ...rec, k: "x" } as Record<string, number | string>; console.log(a, others);
}

// Shapes.
{
  type Shape = { kind: "c"; r: number } | { kind: "s"; w: number; h?: number }; const shapes: Shape[] = [{ kind: "c", r: 1 }, { kind: "s", w: 2 }]; for (const s of shapes) { const t = { ...s, id: 1 }; if (t.kind === "s") console.log(t.w, t); else console.log(t.r, t); const u: Shape = { ...s }; console.log(u); } const pick = (i: number) => shapes[i]; const v = { ...pick(1), tag: "x" }; console.log(v, v.kind); const maybe = shapes.find((s) => s.kind === "s"); console.log({ ...maybe, n: 1 }, { n: 1, ...maybe });
}

// Rest parameters.
{
  function f({ a, ...rest }: Record<string, number>) { return { ...rest, total: a }; } console.log(f({ a: 1, b: 2 }), f({ a: 3 }).total + 1); const g = ({ x = 1, ...o }: { x?: number; [k: string]: unknown } = {}) => ({ ...o, x }); console.log(g(), g({ y: 2, x: 5 }));
}

// Reduce.
{
  const src = [{ k: "a", m: { x: 1 } as Record<string, number> }, { k: "b", m: { y: 2 } }]; const merged = src.reduce((acc, s) => ({ ...acc, ...s.m }), {} as Record<string, number>); console.log(merged); const by = src.reduce<Record<string, { k: string }>>((acc, s) => ({ ...acc, [s.k]: s }), {}); console.log(Object.keys(by), by.a.k); const all = src.map((s) => ({ ...s.m, k: s.k })); console.log(all, all[0].k); const cnt = ["a", "b", "a"].reduce((m, c) => ({ ...m, [c]: (m[c] || 0) + 1 }), {} as Record<string, number>); console.log(cnt);
}

// Setters by key.
{
  interface S { count: number; name: string; tags?: string[] } function upd<K extends keyof S>(s: S, k: K, v: S[K]): S { return { ...s, [k]: v }; } let s: S = { count: 1, name: "a" }; s = upd(s, "count", 2); s = upd(s, "tags", ["t"]); console.log(s); const up2 = (s: S, k: string, v: unknown) => ({ ...s, [k]: v }); const r = up2(s, "zz", 1); console.log(r, r.count + 1, r.name.length); const up3 = (s: S, p: Partial<S>): S => ({ ...s, ...p, tags: [...(s.tags ?? []), ...(p.tags ?? [])] }); console.log(up3(s, { tags: ["u"], count: 9 }));
}

// Constraints.
{
  function setAll<T extends Record<string, unknown>>(o: T, k: string): T & { flag: boolean } { return { ...o, flag: k in o }; } const r = setAll({ a: 1 }, "a"); console.log(r, r.a + 1, r.flag); const q: Record<string, unknown> = { a: 1 }; const w = setAll(q, "b"); console.log(w, w.flag); function up<T extends { id: number }>(l: T[], id: number, p: Partial<T>): T[] { return l.map((x) => (x.id === id ? { ...x, ...p } : x)); } console.log(up([{ id: 1, n: "a" }, { id: 2, n: "b" }], 2, { n: "z" }));
}

// Events.
{
  interface Ev { type: string } interface Msg extends Ev { data: Record<string, unknown> } const seen: unknown[] = []; function emit<E extends Ev>(e: E) { seen.push({ ...e, at: 1 }); } const base: Record<string, unknown> = { u: 1 }; emit<Msg>({ type: "m", data: { ...base, v: [1] } }); emit({ type: "x", ...base }); console.log(seen); function pass(...o: Record<string, unknown>[]) { return o.reduce((a, b) => ({ ...a, ...b }), {}); } console.log(pass(base, { z: 1 }, { ...base, u: 2 }));
}

// Literals as arguments.
{
  function gen<T>(o: T) { return o; } console.log(gen({ ...{ a: 1 }, z: "s" }).z.length);
}

// Inferred type parameters.
{
  function gen<T>(o: T) { return o; } const x: object = { a: 1 }; const r: Record<string, number> = { a: 1 }; console.log(gen({ ...r, z: "s" }).z.length); console.log(gen({ z: "s", ...x }).z.length, gen({ ...r }).a + 1, gen({ ...r }).a.toFixed(1)); function two<T, U>(a: T, b: U): [T, U] { return [a, b]; } const t = two({ ...r, q: 1 }, { ...r }); console.log(t[0].q + t[1].a, t);
}

// Context of spread literals.
{
  interface T { a: number; b?: string; c: boolean } const c = Math.random() < 2; const t: T = { ...{ a: 1 }, ...(c ? { b: "x", c: true } : { c: false }) }; console.log(t); const u: T = { a: 1, c: false, ...(c && { b: "q" }), ...(c ? {} : { c: true }) }; console.log(u); type K = { kind: "x" | "y"; n: number }; const k: K = { ...{ kind: "x" }, ...(c ? { n: 1 } : { n: 2 }) }; console.log(k);
}

// Classes.
{
  class Store { private data: Record<string, number> = {}; static defaults: Record<string, number> = { q: 1 }; opts = { ...Store.defaults, own: true }; set(k: string, v: number): this { this.data = { ...this.data, [k]: v }; return this; } snap() { return { ...this.data, size: Object.keys(this.data).length }; } merge(p: Record<string, number> = {}, ...more: Record<string, number>[]) { this.data = { ...this.data, ...p, ...more[0], ...more[1] }; return this; } } const s = new Store().set("a", 1).set("b", 2); console.log(s.snap(), s.opts, s.opts.own); console.log(s.merge().merge({ c: 3 }, { a: 9 }).snap().size, s.snap());
}

// Options.
{
  interface O { a?: number; b?: { c?: string } } const env: Record<string, string> = { A: "1" }; function cfg(o: O = {}) { const base = { a: 0, b: { c: "d" }, env: { ...env } }; return { ...base, ...o, b: { ...base.b, ...o.b }, env: { ...base.env, MODE: "x", ...(o.a ? { A: String(o.a) } : {}) } }; } console.log(cfg(), cfg({ a: 2, b: { c: "z" } }), cfg({ a: 2 }).env.MODE.length);
}

// Rows.
{
  type Row = Record<string, string | number>; const rows: Row[] = [{ id: 1, n: "a" }, { id: 2, n: "b" }]; const ext = rows.map((r, i) => ({ ...r, i })); console.log(ext, ext[0].i + 1); const ext2: Row[] = rows.map((r) => ({ ...r, n: String(r.n).toUpperCase() })); console.log(ext2); const idx = Object.fromEntries(rows.map((r) => [String(r.id), { ...r }])); console.log(idx); const total = rows.map(({ id, ...r }) => ({ ...r, key: id })); console.log(total); console.log(rows.map((r) => ({ key: 1, ...r })).filter((r) => r.key).length);
}

// Order of evaluation.
{
  let log: string[] = []; const t = (s: string) => { log.push(s); return s; }; const rec = (s: string): Record<string, string> => ({ [t(s)]: s }); const o: Record<string, string> = { a: t("1"), ...rec("2"), b: t("3"), [t("4")]: t("5"), ...rec("6") }; console.log(log, o); log = []; const p = { a: t("1"), ...rec("2"), b: t("3"), ...rec("4"), c: t("5") }; console.log(log, p); log = []; const q = { ...rec("1"), x: { ...rec("2"), y: t("3") }, ...rec("4") }; console.log(log, q);
}

// Nested literals.
{
  const v = { ...{ a: 1, b: { c: 1 } }, ...{ b: { d: 2 } } }; console.log(v, v.b.d); const list = [{ ...{ a: 1 } }, { ...{ a: 2 }, b: 1 }]; console.log(list); const n: { x: number; y: number } = { ...{ x: 1, y: 2 }, y: 3 }; console.log(n); const deep = { l1: { ...{ l2: { ...{ l3: 1 } } } } }; console.log(deep.l1.l2.l3 + 1);
}

// Results of type parameters.
{
  function tag<P>(name: string, p: P) { return { name, ...p }; } console.log(tag("a", { href: "x", class: "c" })); const attrs: Record<string, string> = { id: "i" }; const el = tag("b", { ...attrs, title: "t" }); console.log(el, el.title.length, el.name); const e2 = tag("c", attrs); console.log(e2, e2.name.length); function without<T extends object, K extends keyof T>(o: T, k: K): Omit<T, K> { const { [k]: _, ...r } = o; return r; } console.log(without({ a: 1, b: "s" }, "a").b);
}

// State of a component.
{
  abstract class Base<S extends object> { constructor(protected state: S) {} setState(p: Partial<S> | ((s: S) => Partial<S>)) { this.state = { ...this.state, ...(typeof p === "function" ? p(this.state) : p) }; this.render(); } abstract render(): void; } class C extends Base<{ n: number; tags: Record<string, boolean>; t?: string }> { constructor() { super({ n: 0, tags: {} }); } render() { console.log(this.state, this.state.t); } } const c = new C(); c.setState({ n: 1 }); c.setState((s) => ({ tags: { ...s.tags, ["x" + s.n]: true } })); c.setState((s) => ({ t: "z", n: s.n + 1 })); class D extends Base<Record<string, number>> { render() { console.log(this.state); } } const d = new D({ a: 1 }); d.setState({ b: 2 }); d.setState((s) => ({ a: s.a + 5 }));
}

// Handlers.
{
  class Emitter<E extends Record<string, unknown>> { private hs: Partial<Record<keyof E, ((v: never) => void)[]>> = {}; log: string[] = []; on<K extends keyof E & string>(k: K, f: (v: E[K]) => void) { this.hs = { ...this.hs, [k]: [...(this.hs[k] ?? []), f] }; this.log.push(k); return this; } count() { return Object.keys(this.hs).length; } } const e = new Emitter<{ a: number; b: string }>().on("a", (v) => { v; }).on("b", (v) => { v; }).on("a", () => {}); console.log(e.count(), e.log);
}

// Themes.
{
  const theme = { colors: { red: "#f00", blue: "#00f" }, space: [0, 4, 8] } as const; const over: { colors?: Partial<Record<keyof typeof theme.colors, string>> } = { colors: { red: "r" } }; const t = { ...theme, colors: { ...theme.colors, ...over.colors, green: "g" } }; console.log(t, t.colors.green.length, t.colors.blue, t.space[1]); const map: Record<string, string> = { ...theme.colors, ...over.colors }; console.log(map);
}

// Configuration.
{
  interface Cfg { name: string; retries?: number; headers: Record<string, string>; hooks?: { before?: (h: Record<string, string>) => Record<string, string> } } const dflt: Cfg = { name: "d", retries: 3, headers: { a: "1" }, hooks: { before: (h) => ({ ...h, hooked: "y" }) } }; function mk(c: Partial<Cfg>): Cfg { const m = { ...dflt, ...c }; return { ...m, headers: m.hooks?.before ? m.hooks.before({ ...dflt.headers, ...c.headers }) : { ...m.headers } }; } const m = mk({ headers: { b: "2" } }); console.log(m.name, m.retries, m.headers); console.log(mk({ hooks: undefined, name: "n" }).headers, mk({ hooks: {} }).name);
}

// Defaults of parameters.
{
  function f(o: { [k: string]: number } = {}, { x = 1, ...r }: { x?: number; y?: number } = {}) { return { ...o, ...r, x }; } console.log(f(), f({ a: 1 }, { y: 2 }), f({ x: 9 }, { x: 3 }), f({ a: 1 }).x + 1); const cur = (o: Record<string, number>) => (p: Record<string, number>) => ({ ...o, ...p }); const z = cur({ a: 1 })({ b: 2 }); console.log(z, z.a + z.b); for (const [k, v] of Object.entries({ ...z, c: 3 })) console.log(k, v.toFixed(1)); const { d, ...others } = { ...z, c: 3, d: "s" }; console.log(others, others.c + d.length);
}
