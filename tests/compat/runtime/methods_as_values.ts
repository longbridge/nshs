// Methods read as values: the same function each time, with its name and length.

// Any class.
{
  class C { n = 1; f() { return this.n; } } const c: any = new C(); console.log(c.f === c.f, c.f.name, c.f === new C().f);
}

// Class.
{
  class C { n = 1; f() { return this.n; } } const c = new C(); console.log(c.f === c.f, c.f.name, c.f === new C().f, c.f.call(new C()));
}

// Iface class.
{
  interface I { f(): number } class C { n = 1; f() { return this.n; } } const c: I = new C(); console.log(c.f === c.f, c.f.name, c.f === new C().f);
}

// Iface literal.
{
  interface I { f(): number } const c: I = { f() { return 1; } }; console.log(c.f === c.f, c.f.name); const h = c.f; console.log(h === c.f, h(), typeof h);
}

// Iface arrow.
{
  interface I { f(): number; g: () => number } const fn = () => 3; const c: I = { f: fn, g: fn }; console.log(c.f === fn, c.g === fn, c.f.name, c.g.name);
}

// Iface optional method.
{
  interface I { f?(): number } const fn = () => 3; const c: I = { f: fn }; console.log(c.f === fn, c.f?.name, c.f!()); const hs = new Set<unknown>(); hs.add(c.f); console.log(hs.has(fn));
}

// Iface as listener.
{
  interface L { on(k: string, f: () => void): void } const log: string[] = []; const l: L = { on(k, f) { log.push(k); f(); } }; const { on } = l; on("a", () => log.push("b")); console.log(log, on === l.on);
}

// Listener removal.
{
  interface Target { add(f: () => void): void; remove(f: () => void): void } class T implements Target { fs = new Set<() => void>(); add(f: () => void) { this.fs.add(f); } remove(f: () => void) { this.fs.delete(f); } } class V { n = 0; constructor(public t: Target) { t.add(this.onTick); } onTick() {} stop() { this.t.remove(this.onTick); } } const t = new T(); const v = new V(t); console.log(t.fs.size); v.stop(); console.log(t.fs.size); t.add(v.onTick); t.add(new V(t).onTick); console.log(t.fs.size);
}

// Overridden and super.
{
  class A { f() { return "a"; } } class B extends A { f() { return "b"; } g() { return super.f === this.f; } } const b: A = new B(); console.log(b.f === new B().f, b.f === new A().f, (b as B).g()); const m = new Map<Function, string>(); m.set(b.f, "x"); m.set(new A().f, "y"); console.log(m.size, m.get(new B().f), m.get(new A().f));
}

// Printed.
{
  class A { go(a: number, b: string) {} } const a = new A(); console.log(a.go, [a.go], a.go.length); const x: any = a; console.log(x.go, x.go.length, x.go === a.go); interface G { go(a: number, b: string): void } const g: G = a; console.log(g.go, g.go === a.go, g.go.length);
}

// Includes and index.
{
  interface P { on(): void } const p: P = { on() {} }; const q: P = { on() {} }; const l = [p.on, q.on]; console.log(l.includes(p.on), l.indexOf(q.on), p.on === q.on);
}
