// What the prototype of a class has: its methods and accessors, by name.
class A { x = 1; m(a: number, b: number) { return this.x + a; } get g() { return this.x; } static st() {} } class B extends A { n() { return 2; } m() { return 5; } }
console.log(Object.getOwnPropertyNames(A.prototype), Object.getOwnPropertyNames(B.prototype), Object.keys(A.prototype));
const g: any = A.prototype; console.log(typeof g.m, typeof g.zz, g.m.call(new A(), 1), g.m.length, g.m.name, "m" in g, g.hasOwnProperty("m"), Object.prototype.hasOwnProperty.call(B.prototype, "g"));
console.log(typeof A.prototype.constructor, A.prototype.constructor === A, typeof A.prototype.m, A.prototype.m.length); const b: any = new B(); console.log(Object.getPrototypeOf(b).n.call(b));
for (const k of Object.getOwnPropertyNames(B.prototype)) if (k !== "constructor") console.log(k, typeof (B.prototype as any)[k], b[k]());
function methodsOf(o: object): string[] { const out: string[] = []; let p = Object.getPrototypeOf(o); while (p && p !== Object.prototype) { out.push(...Object.getOwnPropertyNames(p).filter((n) => n !== "constructor")); p = Object.getPrototypeOf(p); } return out; } console.log(methodsOf(new B()));
const d = Object.getOwnPropertyDescriptor(A.prototype, "g"); console.log(typeof d?.get, d?.enumerable, d?.configurable);
{
  class A { m() { return 1; } get g() { return 2; } }
  console.log(Object.getOwnPropertyNames(A.prototype));
  const g = A.prototype; console.log(typeof g.m, typeof A.prototype.constructor, String(JSON), Object.prototype.toString.call(Math));
}
