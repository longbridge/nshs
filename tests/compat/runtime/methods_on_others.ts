// `call`, `apply` and `bind` of methods; methods read by computed names.

// Any literal call.
{
  const a: any = { f() { return this.v; }, v: 3 }; console.log(a.f.call({ v: 1 }), a.f(), a.f.apply({ v: 2 }, []));
}

// Any literal bind.
{
  const a: any = { f() { return this.v; }, v: 3 }; const g = a.f.bind({ v: 9 }); console.log(g());
}

// Typed literal bind.
{
  const a = { f() { return this.v; }, v: 3 }; console.log(a.f.bind({ v: 9 } as any)());
}

// Typed literal bind self.
{
  const a = { f() { return this.v; }, v: 3 }; const f = a.f.bind(a); console.log(f()); const h = a.f.bind({ ...a, v: 4 }); console.log(h());
}

// Any class bind own.
{
  class A { v = 3; f() { return this.v; } } const a: any = new A(); const b: any = new A(); b.v = 7; console.log(a.f.bind(b)(), a.f.call(b), a.f.bind(a)());
}

// Computed method read.
{
  class C2 { n = 1; inc() { return ++this.n; } } const c: any = new C2(); const k: string = "inc"; const m = c[k]; console.log(typeof m, m.name, m === c.inc, k in c);
}

// Value of a method called on another.
{
  class A { v = 3; constructor(v: number) { this.v = v; } f(n: number) { return this.v + n; } } const a = new A(1), b = new A(5); const m = a.f; console.log(m.call(b, 1), m.apply(b, [2]), m.bind(b)(3), m.call(a, 0)); const o: { g: (n: number) => number } = { g: a.f }; console.log(o.g.call(b, 1));
}

// Plain function values.
{
  function f(this: { v: number }, n: number) { return this.v + n; } const g = f; console.log(g.call({ v: 2 }, 1), f.bind({ v: 4 })(1)); const h = (x: number) => x + 1; console.log(h.call(null, 1), h.call({ a: 1 }, 2), h.bind({})(3)); const k: any = h; console.log(k.call({}, 1), k.apply(undefined, [4]), k.bind({}, 6)());
}

// Built-in functions called on something.
{
  const f = console.log; f.call({ a: 1 }, "x"); const o: any = { a: 1 }; const g: any = console.log; g.call(o, "y"); g.apply(o, ["z", 1]); g.bind(o)("w"); const now = performance.now; console.log(typeof now.call(performance)); const has = new Map([[1, 2]]).has; console.log(has.call(new Map([[3, 4]]), 3));
}

// Method without this on another.
{
  class L { tag = "t"; log(s: string) { return `log ${s}`; } } const l = new L(); const f = l.log; console.log(f.call({ q: 1 }, "a")); const o = { log: l.log, other: 1 }; console.log(o.log("b"), o.log.call(o, "c")); const u: any = l; console.log(u.log.call({}, "d"), u.log.bind({ z: 1 })("e"));
}

// Emitter calls listeners on itself.
{
  class E { fs: ((x: number) => void)[] = []; on(f: (x: number) => void) { this.fs.push(f); } emit(x: number) { for (const f of this.fs) f.call(this, x); } } class L { seen(x: number) { console.log("seen", x); } } const e = new E(); e.on(new L().seen); e.on((x) => console.log("arrow", x)); e.emit(3);
}

// Methods moved between objects.
{
  class A { v = 1; constructor(v: number) { this.v = v; } f() { return this.v; } } const a = new A(1), b = new A(2); const o: any = b; console.log(a.f.bind(o)(), a.f.bind(b)()); class H { cb: () => number = () => 0; v = 7; } const h = new H(); h.cb = () => a.f(); console.log(h.cb());
}

// Computed call.
{
  class A { n = 1; inc() { return ++this.n; } add(k: number) { return this.n + k; } } const a: any = new A(); for (const k of ["inc", "add"]) console.log(a[k](2));
}

// Computed call literal.
{
  const o: any = { x: 1, up() { return ++this.x; }, twice: (n: number) => n * 2 }; for (const k of ["up", "twice"]) console.log(o[k](4));
}

// Computed typed key.
{
  class A { n = 1; inc() { return ++this.n; } dec() { return --this.n; } } const a = new A(); for (const k of ["inc", "dec"] as const) { console.log(a[k](), typeof a[k]); } const key: keyof A = "inc"; const f = a[key]; console.log(typeof f);
}
