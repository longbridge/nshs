// Arguments of type any given to built-ins, matches, template strings, functions with properties, objects made from a prototype
declare const nope: any;

// Number checks of any value.
{
  const vs: any[] = [1, "1", null, undefined, 1.5, NaN, {}, [], true]; console.log(vs.map((v) => Number.isInteger(v)), vs.map((v) => Number.isFinite(v)), vs.map((v) => Number.isNaN(v)), vs.map((v) => Number.isSafeInteger(v))); const u: unknown = "x"; console.log(Number.isInteger(u), Number.isFinite(u), Number.isNaN(u)); console.log(vs.filter(Number.isInteger), [1, 2.5].filter(Number.isInteger));
}

// Any given to math and parsers.
{
  const row: any = { v: "3.6", n: 12, b: true, z: null, d: new Date(5) }; console.log(Math.round(row.v), Math.max(row.v, row.n), parseInt(row.n), parseFloat(row.n), parseInt(row.v), isNaN(row.v), isNaN(row.x), isFinite(row.v), Math.abs(row.z), Math.floor(row.b), Math.min(row.d, 9), parseInt(row.x), Math.pow(row.v, 2), Math.floor("7" as any));
}

// Any given to strings.
{
  const row: any = { v: "3.6", n: 12, z: null }; console.log("a12b".includes(row.n), "a12b".indexOf(row.n), "x".concat(row.n, row.z), "1".padStart(row.n, 0 as any), "abc".slice("1" as any), "a1b".split(1 as any), "a1b".replace("1", row.n), encodeURIComponent(row.n), "abc".charAt("1" as any), "ab".repeat("2" as any), "null1".startsWith(row.z), "12a".startsWith(row.n), String.fromCharCode("65" as any), (5).toFixed("2" as any), (255).toString("16" as any));
}

// Search with any.
{
  const n = [1, 2, 3], s = ["a", "b"]; console.log(n.includes("1" as any), n.indexOf("2" as any), s.includes(5 as any), s.includes(undefined as any), s.lastIndexOf(null as any), n.includes(2 as any)); const v: any = "b"; console.log(s.includes(v), s.indexOf(v), n.includes(v)); const o = [{ a: 1 }]; const x: any = o[0]; console.log(o.includes(x), o.indexOf(x), o.includes({} as any), o.includes(5 as any)); const r: readonly ("x" | "y")[] = ["x", "y"]; console.log(r.includes("z" as any), (r as readonly string[]).includes("x"));
}

// Maps with any keys.
{
  const m = new Map<string, number>([["a", 1], ["5", 2]]); const k: any = 5; console.log(m.get(k), m.has(k), m.delete(k), m.get("a" as any), m.has(undefined as any)); const st = new Set(["a"]); console.log(st.has(1 as any), st.has("a" as any), st.delete(null as any)); const w = new WeakMap<object, number>(); const ob = {}; w.set(ob, 1); console.log(w.get(ob as any), w.has(ob as any));
}

// Clone through the prototype.
{
  class A { n = 1; tags: string[] = []; #p = 4; hi() { return "hi" + this.n; } with(n: number): this { const c = Object.create(Object.getPrototypeOf(this)); Object.assign(c, this); c.n = n; return c; } copy(): this { return Object.assign(Object.create(Object.getPrototypeOf(this)), this); } } class B extends A { m = 2; hi() { return "B" + super.hi() + this.m; } } const b = new B(); b.m = 7; const c = b.with(5); console.log(c.hi(), c instanceof B, c, b.copy().hi(), b.copy() !== b, Object.keys(c));
}

// Create from the prototype.
{
  class A { n = 1; hi() { return "hi" + this.n; } } const a: A = Object.create(A.prototype); a.n = 3; console.log(a.hi(), a instanceof A, Object.keys(a), Object.getPrototypeOf(a) === A.prototype);
}

// Call on function with properties.
{
  const f: any = (x: number) => x + 1; f.meta = "m"; console.log(f(1), f.meta, f.length, typeof f, f.call(null, 5), f.apply(null, [6]), f.bind(null, 7)()); const g = Object.assign((x: number) => x * 2, { tag: "t" }); console.log(g(2), g.tag, g.call(null, 3), g.apply(null, [4]), g.bind(null, 5)());
}

// First of anything.
{
  type El<T> = T extends (infer U)[] ? U : T; const first = <T,>(x: T): El<T> => (Array.isArray(x) ? x[0] : x) as El<T>; console.log(first([1, 2]), first("a")); const clone = <T,>(x: T): T => { if (Array.isArray(x)) return x.map(clone) as any; if (x && typeof x === "object") { const o: any = {}; for (const k in x) o[k] = clone(x[k]); return o; } return x; }; console.log(clone({ x: [1, { y: 2 }], s: "k" }), clone(3));
}

// Spreads of odd values.
{
  console.log({ ...[1, 2] }, { ...(() => 1) }, { .../a/ }, { ...new Date(0) }, { ...("ab" as any) }, { ...(5 as any) }); const o: any = { ...("ab" as any), ...[9] }; console.log(o);
}

// Template objects.
{
  function tag(s: TemplateStringsArray, ...v: any[]) { return s; } const f = () => tag`a${1}b`; console.log(f() === f(), JSON.stringify(f()), f().length, f(), f().raw, tag`a` === tag`a`, Array.isArray(f()), Object.keys(f())); const c = new Map<TemplateStringsArray, number>(); const h = (s: TemplateStringsArray, ...v: number[]) => { c.set(s, (c.get(s) ?? 0) + 1); return s.join("|"); }; for (let i = 0; i < 3; i++) h`x${i}y`; console.log(c.size, [...c.values()]);
}

// Hex colours.
{
  const un = (h: string) => { const m = /^#?([a-f\d]{2})([a-f\d]{2})([a-f\d]{2})$/i.exec(h); return m ? m.slice(1).map((x) => parseInt(x, 16)) : null; }; console.log(un("#ff8000"), un("zz")); const [, a, b] = "k=v".match(/(\w)=(\w)/)!; console.log(a.length, b.toUpperCase());
}

// Own iterators.
{
  const it: Iterator<number> = { next: () => ({ value: 1, done: true }) }; console.log(it.next()); console.log(((a, b) => a + b)(...([1, 2] as [number, number])), ((a, b = 3) => a + b)(1), (function (x) { return x * 2; })(4));
}

// Push objects through any arrays.
{
  const a = [{ n: 1 }]; const b: any[] = a; b.push({ n: 2 }); b[0].n = 5; console.log(a, a.length, a[1].n); const add = (xs: any[], x: any) => { xs.push(x); return xs; }; const t: { id: number; name: string }[] = []; add(t, { id: 1, name: "a" }); console.log(t[0].name, t);
}

// Object type.
{
  const o: Object = { a: 1 }; console.log(o, o.toString()); const f = (x: Object) => String(x); console.log(f(5), f("a"), f([1, 2])); const g: Function = (a: number) => a + 1; console.log(g(1), g.length, typeof g, g instanceof Function, g.constructor === Function);
}

// Typeof undeclared.
{
  console.log(typeof nope === "undefined" ? 1 : 2);
}

// Big numbers for people.
{
  console.log((1e21).toLocaleString(), (1234567.891).toLocaleString());
}

// Prototypes and functions called at once.
{
  class A { n = 1; tags: string[] = []; opt?: string; #p = 4; hi() { return "hi" + this.n; } with(n: number): this { const c = Object.create(Object.getPrototypeOf(this)); Object.assign(c, this); c.n = n; return c; } }
  const a = new A(); const b = a.with(3); console.log(b, b.hi(), Object.keys(b), JSON.stringify(b), b.tags === a.tags, a);
  const e: A = Object.create(A.prototype); console.log(e, Object.keys(e), e.n); e.n = 0; console.log(e, Object.keys(e)); e.opt = "x"; e.n = 5; console.log(e, Object.entries(e));
  class Box<T> { constructor(public v: T) {} get() { return this.v; } dup(): Box<T> { const c = Object.create(Object.getPrototypeOf(this)); return Object.assign(c, this); } } console.log(new Box("s").dup().get().length, new Box(4).dup().get() + 1, new Box("s").dup() instanceof Box);
  function mk() { class L { a = 1; m() { return this.a; } } const l = new L(); const k: L = Object.assign(Object.create(Object.getPrototypeOf(l)), l, { a: 7 }); return k.m(); } console.log(mk());
  const d = Object.create(null); d.x = 1; console.log(d.x, Object.keys(d)); const o = Object.create(Object.prototype); o.y = 2; console.log(o); const pd = Object.create({}.constructor.prototype, { z: { value: 3, enumerable: true } }); console.log(pd.z);
  class Ev { constructor(readonly t: string, readonly at = new Date(0)) { } static from(o: object): Ev { return Object.assign(Object.create(Ev.prototype), o); } label() { return this.t + this.at.getTime(); } } console.log(Ev.from({ t: "k", at: new Date(5) }).label()); class Sub extends A { x = 2; } console.log(new Sub().with(9));
}
{
  const g = Object.assign((x: number) => x * 2, { tag: "t" }); console.log(g.call(null, 3), g.apply(null, [4]), g.bind(null, 5)());
  type F = { (a: string): string; x: number }; const h = ((a: string) => a + "!") as F; h.x = 1; console.log(h.call(undefined, "q"), h.x);
  function k(this: void, a: number) { return a + 1; } k.extra = 5; console.log(k.call(undefined, 1), k.extra, k.apply(undefined, [3]), k.bind(undefined, 8)());
  const f: any = (x: number) => x + 1; f.meta = "m"; console.log(f.call(null, 5), f.apply(null, [6]), f.bind(null, 7)());
}
{
  console.log((function (x) { return x * 2; })(4));
  console.log(((a, b = 3) => a + b)(1), ((a, b = "q") => a + b)("s", "t"));
  const t: [number, string] = [1, "z"]; console.log(((a, b) => b.length + a)(...t));
  console.log(((...xs) => xs.length)(1, 2, 3), (({ p }) => p)({ p: 6 }), (([m, n]) => m + n)([1, 2]));
  (function (w, u) { console.log(w.v, u); })({ v: 1 });
}

// Object.assign with instances, and indices of a generic parameter.
{
  class A { n = 1; opt?: string; hi() { return this.n; } }
  const a = new A();
  const p = { ...{}, ...a }; console.log(p, p.n);
  const q = { ...{ z: 1 }, ...a }; console.log(q, q.n, q.z);
  const e = { x: 1 }; const m = Object.assign(e, a); console.log(m.n, m.x, e, m === e);
  const w = Object.assign({ hi() { return "own"; } }, a); console.log(w.n, Object.keys(w)); const z = Object.assign({}, a, { n: "s" }); console.log(z.n);
  const mk = <T extends object>(t: T) => Object.assign({}, t); console.log(mk(a), mk({ k: 1 }).k); class B extends A { set(p: Partial<B>) { Object.assign(this, p); return this; } } console.log(new B().set({ n: 4 }).n, Object.assign(new A(), { n: 9 }).hi());
}
{
  function f<T>(x: T): number { if (x && typeof x === "object") { let n = 0; for (const k in x) { n += (x[k] as any); } return n; } return 0; }
  const u: unknown = { a: 1, b: 2 }; console.log(f(u));
  function m() { const l = <T,>(x: T): number => { if (x && typeof x === "object") { let n = 0; for (const k in x) { n += (x[k] as any); } return n; } return 0; }; console.log(l(u), l({ q: 5 })); } m();
}
