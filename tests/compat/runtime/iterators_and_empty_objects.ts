// Iterators written by hand, defaults of what is taken apart, aliases of typeof, any values.

// Exec destructured with default.
{
  const re = /(?<k>\w+)=(?<v>\w+)/; const { groups } = re.exec("a=b") ?? {}; console.log(groups?.k, groups!.v); const { groups: g2 } = re.exec("ab") ?? {}; console.log(g2); const { a, b } = ([1].length > 0 ? { a: 1, b: 2 } : null) ?? {}; console.log(a, b);
}

// Class value in any.
{
  const C: any = class { v = 1; static s = 2; m() { return this.v; } }; const c = new C(); console.log(c.v, C.s, c.m(), c instanceof C); class A { constructor(public n: number) {} } const K: any = A; console.log(new K(3).n, new K(4) instanceof A);
}

// Function with this in any.
{
  const a: any = { x: 1 }; a.f = function (y: number) { return this.x + y; }; console.log(a.f(2)); const o2 = { x: 1 }; Object.defineProperty(o2, "b", { get() { return this.x + 1; }, enumerable: true }); console.log((o2 as any).b);
}

// Empty literals.
{
  const o = { list: [], n: null, m: {} as Record<string, number> }; console.log(o, o.list.length); const init = { user: null, items: [], err: undefined }; console.log(init); console.log([[], []].length, [[], []].join()); class R { items = []; } console.log(new R().items.length); console.log([].every(() => false), [].at(0), [] + "", JSON.stringify([]), JSON.stringify([[]]), Math.max(...[1, 5], ...[]));
}

// Empty array inferred any.
{
  const e: any[] = []; console.log(e); let m; const o = []; const r = /a/g; while ((m = r.exec("aba"))) o.push([m.index, r.lastIndex]); console.log(o); const q = []; q.push(1); q.push("a"); console.log(q);
}

// Numeric keys destructured.
{
  let a = [1, 2, 3]; const { length: n, 0: z } = a; console.log(n, z);
}

// For in declared key.
{
  const p = { a: 1, b: 2 }; let k: keyof typeof p; let t = 0; for (k in p) t += p[k]; console.log(t);
}

// Spread any call.
{
  const once = <T extends (...a: any[]) => any>(f: T): T => { let d = false, r: any; return ((...a: any[]) => { if (!d) { d = true; r = f(...a); } return r; }) as T; }; let n = 0; const g = once(() => ++n); g(); console.log(g(), n);
}

// Spread any argument.
{
  const flat = (o: any, p = ""): Record<string, any> => Object.keys(o).reduce((a: any, k) => { const v = o[k]; if (v && typeof v === "object") Object.assign(a, flat(v, p + k + ".")); else a[p + k] = v; return a; }, {}); console.log(flat({ a: { b: 1, c: { d: 2 } }, e: [3] }));
}

// Empty object type takes all.
{
  const f = (x: {} | null | undefined) => x?.toString() ?? "nil"; console.log(f(1), f("a"), f(null), f([1, 2])); const g = (x: {}) => typeof x; console.log(g(1), g("s"), g({}), g(true));
}

// Generic iterator class.
{
  class R { i = 0; next() { return this.i < 3 ? { value: this.i++, done: false as const } : { value: undefined, done: true as const }; } [Symbol.iterator]() { return this; } } console.log([...new R()]); class S implements Iterable<number> { constructor(private n: number) {} [Symbol.iterator]() { let i = 0; const n = this.n; return { next: () => i < n ? { value: i++, done: false } : { value: undefined as any, done: true } }; } } console.log([...new S(3)]);
}

// Named class expression.
{
  const C = class Named { static n = Named.name; }; console.log(C.name, C.n, (class {}).name);
}

// Satisfies const.
{
  const cfg = { a: 1, b: ["x"], c: { d: true } } as const satisfies Record<string, unknown>; console.log(cfg.b[0], cfg.c.d);
}

// Date spread.
{
  console.log({ ...(new Date(0) as any) }, { ...[1, 2] }, { ...(() => 1) });
}

// Spread tuple into arrow.
{
  console.log(((a: number, b: number) => a + b)(...([1, 2] as [number, number])));
}

// Shadowed module names in closures.
{
  { const Point = { make: () => 1 }; const h = () => Point.make(); console.log(h()); } class Point { static make() { return 2; } } console.log(Point.make()); function sh() { const Math = { floor: (x: number) => x + 100 }; const g = () => Math.floor(1.5); return g(); } console.log(sh(), Math.floor(1.5));
}

// Methods moved in closures.
{
  { class A { v = 1; constructor(v: number) { this.v = v; } f() { return this.v; } } const a = new A(1), b = new A(2); const h = () => a.f.call(b); console.log(h(), a.f.bind(b)()); }
}

// Spreads of any and records.
{
  const t: any = { z: 1 }; const r: Record<string, any> = { a: 1 }; const u: unknown = { q: 1 }; const n: Record<string, number> = { k: 3 }; console.log({ ...t, ...r }); console.log({ ...r, ...t }); console.log({ x: 1, ...t, ...n }); const w: Record<string, any> = { ...t, b: 2 }; console.log(w); console.log({ ...n, ...(u as object) }); const z: any = null; console.log({ ...r, ...z }, { ...r, ...([5] as any) });
}

// Named class expression in function.
{
  function f() { const K = class Inner { static count = 0; constructor() { Inner.count++; } }; new K(); new K(); return [K.count, K.name]; } console.log(f(), f());
}

// Anonymous class names.
{
  console.log((class {}).name, (class Foo {}).name); const o = { k: class {} }; console.log(o.k.name); const Z = class {}; console.log(Z.name, new Z());
}
