// Defaults of parameters, interfaces that extend classes and literals cast to classes, in functions.
export {};
{
function run0() {
  class E { names: string[] = []; get count() { return this.names.length; } on(k: string): this { this.names.push(k); return this; } static make() { return new E(); } }
  interface S extends E { id: string }
  class SI extends E implements S { id = "s1"; sent: string[] = []; }
  const s: S = new SI(); console.log(s.on("a").id, s.count);
}
run0();
}
{
function run1(q: number) {
  interface I { id: string; n: number[] }
  class A implements I { id = "s"; n = [q]; }
  class B { static make() { return new B(); } } class C extends B implements I { id = "s"; n = [1]; }
  const i: I = new A(); console.log(i.n, new C().n);
}
run1(4);
}
{
function run2() {
  let n = 0; const nx = () => { n++; return n; };
  const f = ({ a = (() => { n += 10; return n; })(), b = () => n } = {}) => { n++; return [a, b(), n]; }; console.log(f(), n);
  const y = 4; function g({ q = y } = {}, z = q + y) { return [q, z]; } console.log(g(), g({ q: 1 }));
  console.log(h()); const base = 3; function h({ k = 1 } = {}, l = k) { return k + l; } console.log(i(2)); function i(a: number, b = a * base) { return b; }
  function outer(x: number, { inc = () => { x++; } } = {}) { inc(); inc(); return x; } console.log(outer(1), nx(), outer(1, { inc() {} }));
}
run2();
}
