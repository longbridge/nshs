// The own properties of objects: in the order they were written, also those that are undefined; the static fields of classes.

// Optional properties, assigned later.
{
  type O = { a?: number; b?: number; c?: string; d: number };
  const base: O = { d: 0 };
  const f = (o: O, v?: number) => { o.b = v; return o; };
  console.log(Object.keys(f({ d: 1 })), Object.keys(f({ d: 1, a: 2 }, 3)), { ...{ b: 5 }, ...f({ d: 1 }) });
  const p: O = { ...base, ...{ a: undefined } }; console.log(Object.keys(p)); p.a = 1; p.c = "x"; p.b = 2; console.log(Object.keys(p), JSON.stringify(p));
  delete p.a; console.log(Object.keys(p)); p.a = 9; console.log(Object.keys(p), "a" in p);
  const x: any = f({ d: 7 }); x.c = undefined; x.zz = 1; x.a = 3; console.log(Object.keys(x), x);
  const js: O = JSON.parse('{"c":"q","d":4}'); js.b = undefined; js.a = 1; console.log(Object.keys(js), JSON.stringify(js), js);
  interface I { m?: number; n: string } const mk = (n: string): I => ({ n }); const i = mk("k"); i.m ??= 4; console.log(Object.entries(i)); i.m = undefined; console.log(i, Object.keys(i).length);
  const k: keyof O = "b"; const w: O = { d: 1 }; w[k] = undefined; w["a"] = 1; console.log(Object.keys(w));
  for (let n = 0; n < 3; n++) { const t: O = { d: n }; if (n > 0) t.c = "c" + n; if (n > 1) t.a = n; console.log(Object.keys(t).join()); }
  let s: O = { d: 1 }; ({ a: s.a, b: s.b } = { a: 1, b: undefined as number | undefined }); console.log(s);
  const cp = Object.assign({ d: 1 } as O, { b: undefined, a: 2 }); console.log(cp);
}

// Static fields.
{
  class S { static b = "x"; static a = 1; private static p = 3; static #h = 4; static get g() { return S.#h; } static m() {} }
  console.log(Object.keys(S), Object.entries(S), JSON.stringify(Object.assign({}, S)), JSON.stringify({ ...S }), Object.values(S));
  class Color { static readonly RED = new Color("r"); static readonly GREEN = new Color("g"); constructor(readonly n: string) {} static all() { return Object.values(Color); } static names() { return Object.keys(this); } }
  console.log(Color.all().map((c) => (c as Color).n), Color.names());
  function local(z: number) { class L { static q = z; static r = z + 1; } return Object.entries(L); } console.log(local(4));
  console.log(Object.keys(class { static u = 1 }), Object.hasOwn(S, "a"), "b" in S, Object.keys(class {}));
  class En { static A = "a" as const; static B = "b" as const; } type V = (typeof En)[keyof typeof En]; console.log((Object.values(En) as string[]).includes("b"));
}

// What may be an empty object.
{
  function f(o: { a?: { b?: number }; c?: [number?] } = {}) { const { a: { b = 5 } = {} } = o; return b; } console.log(f(), f({ a: { b: 1 } }), f({ a: {} }));
  type P = { x?: number; y?: string }; function g(p?: P) { const { x = 1, y } = p ?? {}; return [x, y]; } console.log(g(), g({ x: 2, y: "z" }));
  const m = "k=v".match(/(?<k>\w)=(?<v>\w)/); const { k, v } = m?.groups ?? {}; console.log(k, v);
  const u: { name: string } | null = Math.random() > 2 ? null : { name: "n" }; const { name } = u || {}; console.log(name);
  const { q } = u ? { q: 1 } : {}; console.log(q);
  const none = (): { s: string } | null => null;
  let s: string | undefined; ({ s } = none() ?? {}); console.log(s);
  const d: any = { p: 1, r: 2 }; for (const [k2, n] of Object.entries<number>(d)) console.log(k2, n + 1); console.log(Object.values<number>(d).reduce((a, b) => a + b, 0));
  const rec: Record<string, string[]> = { a: ["x"] }; console.log(Object.entries<string[]>(rec).map(([k, v]) => k + v.join()));
}

// `x.constructor` used as the class it is.
class A { static s = 1; m() { return 1; } n = 0; inc() { (this.constructor as any).s++; (this.constructor as typeof A).s += 10; return A.s; } }
class B extends A { static s = 5; }
const a = new A(); (a.constructor as any).n = 2; console.log((A as any).n, a.n, a.inc(), new B().inc(), B.s, (a.constructor as any).name, (a.constructor as any) === A, Object.keys(A));
abstract class Shape { area() { return 0; } copy(): this { return new (this.constructor as new () => this)(); } } class Sq extends Shape { w = 2; area() { return this.w; } } class Ci extends Shape { r = 3; area() { return this.r; } }
const xs: Shape[] = [new Sq(), new Ci()]; console.log(xs.map((x) => x.copy().area()), xs.map((x) => x.copy()));
