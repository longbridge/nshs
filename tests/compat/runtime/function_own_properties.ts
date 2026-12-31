// Functions with properties: their keys, entries, JSON, spreads and defined properties.
{
  function f() {} f.a = 1; f.b = "x"; f.c = () => 1;
  console.log(Object.keys(f), Object.entries(f).length, "a" in f, f.hasOwnProperty("a"), JSON.stringify(f));
  for (const k in f) console.log(k);
  const g: { (): void; z?: number; y?: number } = () => {}; g.y = 1; g.z = 2;
  console.log(Object.keys(g), typeof g, Object.values(g));
  function h() {} console.log(Object.keys(h));
  Object.defineProperty(h, "hid", { value: 1, enumerable: false }); Object.defineProperty(h, "vis", { value: 2, enumerable: true });
  console.log(Object.keys(h), Object.getOwnPropertyNames(h).includes("hid"));
  const k = Object.assign(() => 5, { p: 1, q: 2 }); console.log(Object.keys(k), k(), k.p, { ...k });
  const a: any = f; a.d = 4; console.log(Object.keys(a), a.d);
  class C { static s = 1; static m() {} } console.log(Object.keys(C));
  console.log(Object.keys(() => 1), typeof f, typeof C);
}
{
  function h() { return 1; }
  Object.defineProperty(h, "hid", { value: 1, enumerable: false }); Object.defineProperty(h, "vis", { value: 2, enumerable: true });
  console.log(Object.keys(h));
}
{
  function h() { return 1; }
  (h as any).x = 5; (h as any).y = 6;
  console.log(Object.keys(h), (h as any).x, JSON.stringify(h), h());
  const a: any = () => 2; a.z = 1; console.log(Object.keys(a), a.z, a(), "z" in a, a.hasOwnProperty("z")); delete a.z; console.log(Object.keys(a), a.z);
}
{
  type Sig<T> = { (): T; set(v: T): void; peek: () => T };
  function signal<T>(v: T): Sig<T> { const s = (() => v) as Sig<T>; s.set = (x: T) => { v = x; }; s.peek = () => v; return s; }
  const s = signal(3); s.set(4); console.log(s(), s.peek(), Object.keys(s), JSON.stringify({ s, n: 1 }), typeof s);
  function tag(strings: TemplateStringsArray, ..._: number[]) { return strings.raw.join(); } tag.version = "1"; tag.sub = function () { return this === tag; };
  console.log(tag`a${1}b`, tag.sub(), Object.keys(tag), Object.entries(tag).length);
  const copy = { ...tag, extra: true }; console.log(typeof copy, Object.keys(copy), copy.version, JSON.stringify(copy));
  const { version, ...others } = tag; console.log(version, typeof others, Object.keys(others));
  const generic = <F extends (...a: any[]) => any>(f: F, name: string) => Object.assign(f, { label: name });
  const g = generic((a: number) => a + 1, "inc"); console.log(g(1), g.label, Object.keys(g), JSON.stringify([g]));
  const dyn: any = generic(() => 1, "d"); dyn.more = [1]; console.log(Object.keys(dyn), JSON.stringify(dyn), JSON.stringify({ dyn }), { ...dyn });
  for (const k in dyn) console.log(k); console.log("label" in dyn, Object.hasOwn(dyn, "more"), dyn.hasOwnProperty("nope"), Object.values(dyn));
  Object.defineProperty(dyn, "secret", { value: 1, enumerable: false }); console.log(Object.keys(dyn), dyn.secret); delete dyn.more; console.log(Object.keys(dyn));
  class C { static a = 1; static b() {} static #c = 2; static get d() { return C.#c; } } (C as any).e = 5; console.log(Object.keys(C), JSON.stringify(C), JSON.stringify({ C, z: 0 }), { ...C });
  const withJson = Object.assign(() => 1, { toJSON: () => "J" }); console.log(JSON.stringify(withJson), JSON.stringify({ withJson }));
  console.log(JSON.stringify({ f() {}, g: 1 }, (k, v) => typeof v === "function" ? "fn" : v), JSON.stringify(g, null, 2), JSON.stringify({ g, h: { g } }, null, 1));
  function deep(x: { (): number; meta?: { a: number } }) { x.meta = { a: 1 }; return Object.keys(x); } console.log(deep(() => 1));
  const merged = Object.assign({}, g, { z: 1 }); console.log(merged, typeof merged);
  async function af() {} af.x = 1; console.log(Object.keys(af)); function* gf() {} gf.y = 2; console.log(Object.keys(gf));
}
{
  function f(x: number) { return x + 1; }
  f.count = 5;
  const w2 = Object.assign(f, { extra: 1 });
  console.log(w2(1), w2.extra, Object.keys(w2));
  const g = Object.assign((s: string) => s + "!", { bang: true });
  const both = Object.assign(f, g); console.log(both(2), both.bang, both.count, Object.keys(both));
  const again = Object.assign(w2, { more: "m" }, { y: 1 }); console.log(again(3), again.more, again.y, again.count, { ...again });
  const plain = Object.assign({ base: 1 }, f); console.log(plain, typeof plain);
  const jf: any = () => 1; jf.toJSON = () => "from"; console.log(JSON.stringify(jf), JSON.stringify([jf, () => 1]));
}
{
  function f(x: number) { return x + 1; }
  f.count = 5;
  const w2 = Object.assign(f, { extra: 1 });
  const again = Object.assign(w2, { more: "m" }, { y: 1 }); console.log(again(3), Object.keys(again), JSON.stringify({ again }), again.more, again.y);
  interface Tool { (n: number): number; label?: string; opts?: { a: number } }
  function build(t: Tool, extra: Partial<{ label: string; opts: { a: number } }>) { const r = Object.assign(t, extra); return [r(1), r.label, Object.keys(r).join(), r.opts?.a]; }
  console.log(build((n) => n * 2, { label: "x" }), build((n) => n, { opts: { a: 3 } }), build((n) => n, {}));
  const { extra: ex, ...restOf } = again; console.log(ex, Object.keys(restOf), typeof restOf);
}
