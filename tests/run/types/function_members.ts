// Fields and accessors whose values are functions stand for the methods of
// interfaces; a function in a field narrowed first is called on its object.
{
  interface I { m(n: string): number } interface Q { m?(n: string): number }
  class A implements I { v = 1; m = (n: string) => n.length + this.v; }
  class B { v = 1; get m() { return (n: string) => n.length * 10 + this.v; } }
  class D { #f = (n: string) => n.length; get m() { return this.#f; } set m(f) { this.#f = f; } }
  const l: I[] = [new A(), new B(), new D()]; for (const i of l) console.log(i.m("abc"));
  const q: Q[] = [new A(), new B(), new D()]; for (const i of q) { console.log(i.m?.("abc")); }
}
{
  class V { x = 1; f: (() => void) | undefined = undefined; go() { if (this.f !== undefined) return this.f(); } go2() { if (this.f !== undefined) return this.f.call(this); } }
  const v = new V(); v.f = function (this: V) { this.x = 50; }; try { v.f(); console.log(v.x); } catch (e) { console.log("a", String(e)); }
  v.x = 0; try { v.go(); console.log(v.x); } catch (e) { console.log("b", String(e)); } v.x = 0; try { v.go2(); console.log(v.x); } catch (e) { console.log("c", String(e)); }
}
{
  class V { x = 1; f: () => void = () => {}; go() { this.f(); } }
  const v = new V(); v.f = function (this: V) { this.x = 50; }; v.go(); console.log(v.x);
}
{
  class V { x = 1; f: (() => void) | undefined = undefined; go() { if (this.f) this.f(); } go3() { this.f?.(); } go4() { if (this.f !== undefined) { return this.f(); } } }
  const v = new V(); v.f = function (this: V) { this.x++; }; for (const k of [() => v.go(), () => v.go3(), () => v.go4()]) { try { k(); console.log(v.x); } catch (e) { console.log(String(e)); } }
}
{
  class A { n = 1; f(a: number) { return a + this.n; } } const a = new A(); const g = a.f.bind(a); console.log(g.name, g); const h = a.f; const o = { x: a.f.bind(a), y: h }; console.log(o);
  class B { m: (a: number) => number; n = 1; constructor() { this.m = this.f.bind(this); } f(a: number) { return a + this.n; } } console.log(new B());
  class C { n = 1; constructor() { this.f = this.f.bind(this); } f(a: number) { return a + this.n; } } console.log(new C(), new C().f.name); const c = new C(); console.log(c);
}
