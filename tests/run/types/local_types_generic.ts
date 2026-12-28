// Local types and classes that use the type parameters and variables of the
// generic function or class around them.
function g<T>(x: T) {
  type B = { v: T };
  const b: B = { v: x };
  return b.v;
}
console.log(g(1), g("s"));
function mk(a: string) {
  type T = typeof a;
  const b = 5;
  type U = typeof b | T;
  const u: U = 5;
  const t: T = "x";
  return [u, t];
}
console.log(mk("q"));
class Z<T> {
  constructor(public z: T) {}
  m() {
    type L = T[];
    const l: L = [this.z];
    return l;
  }
  n() {
    class W {
      q: T;
      constructor(o: Z<T>) {
        this.q = o.z;
      }
    }
    return new W(this).q;
  }
}
console.log(new Z(1).m(), new Z("b").m(), new Z(1).n(), new Z("b").n());
