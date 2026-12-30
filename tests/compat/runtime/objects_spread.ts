// Spreads and rests of objects that have more, or fewer, properties than their types tell, in the order they have them.

// Spread interface order.
{
  interface P { b: number; a: string } const mk = (): P => ({ a: "x", b: 1 }); const p = mk(); console.log({ ...p }, Object.keys({ ...p }), JSON.stringify({ ...p, c: 1 }));
}

// Spread interface extra properties.
{
  interface I { n: number } const o = { n: 1, extra: "e" }; const i: I = o; console.log({ ...i }, JSON.stringify({ ...i })); class D { n = 1; m = 2; g() {} } const j: I = new D(); console.log({ ...j }); function f(p: I) { return { ...p, n: p.n + 1 }; } console.log(f(o));
}

// Spread optional.
{
  interface I { a?: number; b?: string; c: boolean } const i: I = { c: true, a: 1 }; const s = { ...i }; console.log(s, Object.keys(s), "b" in s); const t: I = { ...i, b: "x" }; console.log(t);
}

// Spread class.
{
  class C { x = 1; #p = 2; y = "s"; f() { return this.#p; } get g() { return 1; } } const c = new C(); const s = { ...c }; console.log(s, Object.keys(s));
}

// Spread subclass.
{
  class A { x = 1; } class B extends A { y = 2; } const a: A = new B(); console.log({ ...a }, Object.keys({ ...a }));
}

// Assign from interface.
{
  interface I { n: number; f?(): number } class C { n = 1; f() { return 1; } } const i: I = new C(); const o: Partial<I> = Object.assign({}, i); console.log(o, Object.keys(o));
}

// Rest of interface.
{
  interface I { n: number; f(): number; b: string } class C { b = "b"; n = 1; f() { return 1; } } const i: I = new C(); const { n, ...rest } = i; console.log(n, rest, Object.keys(rest));
}

// Dict from interface with more.
{
  interface P { a: number } const o = { b: "x", a: 1, c: [1] }; const p: P = o; const d: Record<string, any> = { ...p, z: 1 }; console.log(d, Object.keys(d)); const u: Record<string, unknown> = { first: 0, ...p, a: 5 }; console.log(u);
}

// Dict optional.
{
  interface P { a?: number; b?: string } const p: P = { b: "x" }; const d: Record<string, unknown> = { ...p }; console.log(d, "a" in d); const q: P = { a: undefined, b: "y" }; console.log({ ...q }, { ...q } as Record<string, unknown>, Object.keys({ ...q }));
}

// Expected narrower.
{
  interface S { w: number; h?: number } const wide = { h: 2, extra: true, w: 1 }; const s: S = { ...wide }; console.log(s, JSON.stringify(s)); function f(x: S) { return Object.keys(x).join(); } console.log(f({ ...wide, w: 5 }), f({ ...wide, extra: 1 } as S));
}

// Defaults and options.
{
  interface O { a?: number; b?: string; c?: boolean } const def = { a: 1, b: "d", c: false }; function g(o: O = {}) { const r = { ...def, ...o }; return r; } console.log(g(), g({ b: "x" }), g({ c: true, a: 2 }), g({ a: undefined }), g({ b: "q", d: 9 } as any));
}

// Union parts.
{
  type A = { k: "a"; x: number } | { k: "b"; y: string }; function m(a: A) { return { ...a, n: 1 }; } console.log(m({ k: "a", x: 1 }), m({ y: "s", k: "b" }), Object.keys(m({ y: "s", k: "b" })));
}

// Conditional.
{
  const c = Math.random() < 2; const o = { ...(c && { a: 1 }), b: 2, ...(c ? {} : { a: 5 }), ...(c ? { b: 3, z: 4 } : {}) }; console.log(o, Object.keys(o)); const n = { ...(c ? null : { q: 5 }), r: 1 }; console.log(n, "q" in n); const u = { ...(c ? undefined : {}), r: 1 }; console.log(u);
}

// Unknown between.
{
  const src: unknown = { m: 1, a: 9, z: 2 }; const o = { a: 1, ...(src as object), z: 5, y: 6 }; console.log(o, Object.keys(o)); const x: any = { p: 1, q: 2 }; console.log({ q: 0, ...x, p: 7 });
}

// Getters once.
{
  let n = 0; const o = { get v() { n++; return n; }, w: 1 }; const s = { ...o }; console.log(s, s.v, s.v, n); interface V { w: number } const i: V = o; const t = { ...i }; console.log(t, n);
}

// In and delete after.
{
  interface P { a: number; b?: number } const o = { x: 1, a: 2, b: 3 }; const s: any = { ...(o as P), c: 1 }; delete s.x; s.d = 1; delete s.b; s.b = 7; console.log(s, "x" in s, "d" in s); for (const k in s) console.log(k);
}

// State updates.
{
  interface St { n: number; items: { id: number; done: boolean }[]; f?: string } let st: St = { n: 0, items: [{ id: 1, done: false }] }; for (let i = 0; i < 5; i++) st = { ...st, n: st.n + 1, items: st.items.map((x) => (x.id === 1 ? { ...x, done: !x.done } : x)) }; st = { ...st, f: "x" }; console.log(st, JSON.stringify(st));
}

// Numeric keys.
{
  interface P { b: number } const o = { b: 1, 2: "t", 1: "o" }; const p: P = o; console.log({ ...p, a: 0 }, Object.keys({ z: 1, ...p }));
}

// Symbol keys.
{
  const s1 = Symbol("s"); interface P { b: number } const o = { [s1]: 1, b: 2 }; const p: P = o; const c = { ...p }; console.log(c, (c as any)[s1], Object.getOwnPropertySymbols(c).length);
}

// Nested in calls.
{
  interface P { id: number; name?: string } function row(p: P) { return p; } const all = [{ id: 1, tag: "t" }, { tag: "u", id: 2 }]; const rows = all.map((r) => row({ ...r, name: "n" + r.id })); console.log(rows, rows.map((r) => ({ ...r, id: r.id * 2 })));
}

// Class into wider.
{
  class C { a = 1; private s = "p"; #h = 3; b?: number; get g() { return this.#h; } m() {} } const c = new C(); console.log({ ...c }, Object.keys({ ...c, z: 1 })); interface I { a: number } const i: I = c; console.log({ ...i }, { ...i, a: 2 });
}

// Destructured rest with more.
{
  interface P { a: number; b: number } const o = { z: 1, a: 1, y: "s", b: 2 }; const { a, ...r } = o as P; console.log(a, r, Object.keys(r)); function h({ a, ...rest }: P) { return { ...rest, a: a + 1 }; } console.log(h(o));
}

// Array elements.
{
  const base: { a: number }[] = [{ a: 1 }, { a: 2 }]; const more = base.map((x, i) => ({ ...x, i })); const again = more.map((x) => ({ ...x, a: x.a + 1 })); console.log(again, JSON.stringify(again)); const only: { a: number }[] = again; console.log(only.map((x) => ({ ...x })));
}

// Accessors.
{
  interface P { a: number } const o = { a: 1, get b() { return this.a * 2; } }; const p: P = o; const s = { ...p, set x(v: number) { this.a = v; }, get x(): number { return this.a; }, get y(): number { return this.a; } }; s.x = 5; console.log(s, s.y, Object.keys(s));
}

// Extra props of parsed.
{
  interface U { id: number; name: string } const u: U = JSON.parse('{"extra":true,"name":"n","id":1,"list":[1,2]}'); console.log(u, JSON.stringify(u), Object.keys(u)); const v = JSON.parse('{"id":2,"name":"m","x":{"y":1}}') as U; v.name = "k"; console.log(JSON.stringify(v), (v as any).x.y);
}

// Extra nested.
{
  interface P { items: { id: number }[] } const p: P = JSON.parse('{"items":[{"id":1,"t":"a"},{"t":"b","id":2}],"n":3}'); console.log(JSON.stringify(p), p.items[1].id); p.items[0].id = 7; console.log(JSON.stringify(p.items)); const q = { ...p.items[0], id: 8 }; console.log(q);
}

// Order and optional.
{
  interface P { a?: number; b?: number; c: string } const p = JSON.parse('{"c":"x","b":1}') as P; console.log(p, Object.keys(p), "a" in p); p.a = 5; console.log(p);
}

// Round trip of settings.
{
  interface Settings { theme: string; size?: number } function load(s: string): Settings { return JSON.parse(s); } const st = load('{"version":3,"theme":"dark","plugins":{"a":1}}'); st.theme = "light"; st.size = 2; console.log(JSON.stringify(st));
}

// Reviver and arrays.
{
  interface T { at: Date; n: number } const t = JSON.parse('[{"n":1,"at":"2020-01-01T00:00:00.000Z","z":null}]', (k, v) => (k === "at" ? new Date(v) : v)) as T[]; console.log(t[0].at.getFullYear(), t, JSON.stringify(t));
}

// Keys function added.
{
  const o = { neg: (x: number) => -x }; (o as any).sq = (x: number) => x; console.log(Object.keys(o), Object.keys(o as any), "sq" in o); const p = { n: 1 }; (p as any).f = () => 1; (p as any).m = 2; console.log(Object.keys(p), p);
}

// Keys for in.
{
  const o = { neg: (x: number) => -x }; (o as any).sq = (x: number) => x; for (const k in o) console.log(k); console.log(Object.entries(o).length, { ...o }, JSON.stringify(Object.keys({ ...o })));
}

// In unknown key.
{
  const o = { a: 1 }; console.log("b" in o, "a" in o); function f(x: { a: number }) { return "b" in x ? (x as any).b : "no"; } console.log(f({ a: 1, b: 2 } as { a: number }), f(o)); type U = { a: number } | { c: number }; const u: U = o; console.log("zz" in u, "a" in u);
}

// In variable key.
{
  const o = { a: 1 }; (o as any).q = 1; for (const k of ["a", "b", "q"]) console.log(k, k in o); interface P { a: number } const p: P = o; for (const k of ["a", "b", "q"]) console.log(k, k in p);
}
