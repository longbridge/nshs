// Local types and classes in generators, async functions, loops, closures
// and namespaces.
async function a1(xs: number[]) {
  interface Row {
    id: number;
    tag?: string;
  }
  const rows: Row[] = [];
  for (const x of xs) {
    type Pair = [number, Row];
    const p: Pair = [x, { id: x }];
    await null;
    class Acc {
      sum = 0;
      add(p: Pair) {
        this.sum += p[0];
        return this;
      }
    }
    rows.push(p[1]);
    const acc = new Acc().add(p);
    await null;
    acc.add([1, { id: 4, tag: "t" }]);
    rows.push({ id: acc.sum });
  }
  return rows;
}
a1([1, 2]).then((r) => console.log(JSON.stringify(r)));
function* g1(): Generator<{ y: number }> {
  interface Y {
    y: number;
  }
  for (let i = 0; i < 2; i++) {
    const v: Y = { y: i };
    yield v;
  }
}
console.log([...g1()]);
function sh(A: number) {
  const f = (x: number) => {
    class A {
      v = x;
      static n = 3;
      get q() {
        return this.v * A.n;
      }
    }
    return new A();
  };
  const r = f(A);
  return r.q + A;
}
console.log(sh(2));
function ext(k: string) {
  interface Shape {
    area(): number;
    readonly name: string;
  }
  abstract class Base implements Shape {
    constructor(readonly name: string) {}
    abstract area(): number;
    toString() {
      return `${k}:${this.name}:${this.area()}`;
    }
  }
  class Sq extends Base {
    constructor(private s: number) {
      super("sq");
    }
    area() {
      return this.s ** 2;
    }
  }
  class Ci extends Base {
    area() {
      return 3;
    }
  }
  const all: Shape[] = [new Sq(2), new Ci("ci")];
  return all.map((s) => String(s) + (s instanceof Sq) + (s instanceof Base)).join();
}
console.log(ext("k"));
function rec(n: number): number {
  class N {
    constructor(
      public v: number,
      public next: N | null,
    ) {}
    len(): number {
      return 1 + (this.next ? this.next.len() : 0);
    }
  }
  let l: N | null = null;
  for (let i = 0; i < n; i++) l = new N(i, l);
  return l ? l.len() : 0;
}
console.log(rec(4));
const C1 = (() => {
  class A {
    x = 1;
  }
  return A;
})();
const C2 = (() => {
  class A {
    x = "s";
  }
  return A;
})();
console.log(new C1().x, new C2().x, new C1(), C1.name, C2.name);
function gen<T>(t: T) {
  class A {
    t = t;
  }
  const K = A;
  return [new K(), K.name, new K() instanceof A] as const;
}
console.log(gen(1), gen("s"));
namespace NS {
  export function f() {
    interface P {
      q: number;
    }
    const p: P = { q: 1 };
    {
      interface P {
        r: string;
      }
      const p2: P = { r: "r" };
      return p2.r + p.q;
    }
  }
}
console.log(NS.f());
try {
  class E1 extends Error {
    code = 5;
    constructor(m: string) {
      super(m);
      this.name = "E1";
    }
  }
  throw new E1("x");
} catch (e) {
  console.log((e as Error).name, (e as Error).message);
}
{
  enum Col {
    Red = "r",
    Blue = "b",
  }
  const c: Col = Col.Red;
  const d: Col = Col.Red;
  console.log(c, d);
}
{
  interface M {
    a: number;
  }
  interface M {
    b: number;
  }
  const m: M = { a: 1, b: 2 };
  console.log(m);
}
for (const x of [1]) {
  type Q = { x: number };
  const q: Q = { x };
  console.log(q);
}
if (true) {
  const Cx = class {
    z = 1;
  };
  console.log(new Cx().z);
}
