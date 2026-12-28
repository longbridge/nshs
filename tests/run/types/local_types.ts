// Types declared inside functions and blocks: visible in their block only,
// before their declaration too, merged by name in one block, and with the
// type parameters of the function around them.
function f(n: number) {
  interface P {
    x: number;
    y?: string;
  }
  type Q = P & { z: boolean };
  const p: P = { x: n };
  const q: Q = { x: n, y: "a", z: true };
  if (n > 1) {
    interface P {
      name: string;
    }
    const p2: P = { name: "in" };
    console.log(p2.name);
  }
  return p.x + (q.z ? 1 : 0);
}
console.log(f(1), f(2));
{
  type T = "a" | "b";
  const t: T = "a";
  interface I {
    m(): T;
  }
  class C implements I {
    m(): T {
      return t;
    }
  }
  const i: I = new C();
  console.log(i.m());
}
{
  type T = number;
  const t: T = 4;
  console.log(t);
}
function g<T>(x: T) {
  interface Box {
    v: T;
    next?: Box;
  }
  type Fn = (b: Box) => T;
  const b: Box = { v: x, next: { v: x } };
  const f: Fn = (b) => (b.next ? f(b.next) : b.v);
  return f(b);
}
console.log(g(1), g("s"));
function h() {
  interface A<T> {
    v: T;
  }
  const go = () => {
    const a: A<string> = { v: "x" };
    return a;
  };
  return go();
}
console.log(h().v);
const arrow = () => {
  type K = { k: number }[];
  const ks: K = [{ k: 1 }];
  return ks[0].k;
};
console.log(arrow());
class C {
  m() {
    interface R {
      r: number;
    }
    const r: R = { r: 5 };
    return r;
  }
}
console.log(new C().m().r);
function later() {
  const v: Late = { a: 1 };
  interface Late {
    a: number;
  }
  return v.a;
}
console.log(later());
function sw(x: number) {
  switch (x) {
    case 1: {
      type T = string;
      const t: T = "one";
      return t;
    }
    default: {
      type T = string[];
      const t: T = ["n"];
      return t[0];
    }
  }
}
console.log(sw(1), sw(2));
enum Top {
  A,
}
function en() {
  enum E {
    X = 5,
    Y,
  }
  return E.Y;
}
console.log(en(), Top.A);
