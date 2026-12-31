// Instances of a class as mapped types of it, whose properties are its methods.
class S1 {
  a = 1;
  m() { return "m"; }
  kq(x: number) { return x + this.a; }
  get g() { return this.a * 10; }
}
class S2 extends S1 { more(x: string) { return x + this.a; } }
type Same<T> = { [K in keyof T]: T[K] };
type Methods<T> = { [K in keyof T as T[K] extends Function ? K : never]: T[K] };
type Some<T> = { [K in keyof T]?: T[K] };
type Named<T> = { [K in "a" | "kq"]: K extends keyof T ? T[K] : never };
type Mutable<T> = { -readonly [K in keyof T]: T[K] };
const same: Same<S1> = new S1();
console.log(same.kq(7), same.m(), same.a, same.g);
const methods: Methods<S2> = new S2();
console.log(methods.kq(8), methods.more("x"));
const some: Some<S1> = new S1();
console.log(some.kq?.(9), some.a);
const named: Named<S1> = new S1();
console.log(named.kq(1));
function mutable<T>(x: T): Mutable<T> { return x; }
const m = mutable(new S1());
m.a = 5;
console.log(m.kq(3), m.g);
const f = same.kq;
console.log(typeof f, f.name);
interface Shape { area(): number; name: string }
const shape: Same<Shape> = { area: () => 4, name: "sq" };
console.log(shape.area(), shape.name);
{
  class Inner { v = 2; twice() { return this.v * 2; } }
  const i: Methods<Inner> = new Inner();
  console.log(i.twice());
}
