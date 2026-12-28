// Dictionaries, `in`, `delete` and array holes.
export {};
const m: Record<string, number> = Object.create(null);
m.a = 1;
console.log(m.a, "a" in m, Object.keys(m).join());
const d = Object.create(null) as {
  [k: string]: string[];
};
(d["x"] ??= []).push("q");
console.log(d.x.length);
interface O {
  a?: number;
}
const o: O = Object.create(null);
o.a = 3;
console.log(o.a);
const z = Object.create(null);
z.k = 5;
console.log(z.k);
class Cache {
  private m: Record<string, number> = Object.create(null);
  add(k: string) {
    this.m[k] = (this.m[k] ?? 0) + 1;
    return this.m[k];
  }
}
const c = new Cache();
c.add("x");
console.log(c.add("x"));
function mk(): Record<string, string> {
  return Object.create(null);
}
const q = mk();
q.z = "Z";
console.log(q.z, "toString" in q);
const n = Object.create(null) as Record<string, number>;
n.a = 1;
console.log(n.a);
{
  const d: Record<string, number> = { a: 1 };
  console.log(Object.assign({} as Record<string, number>, d));
  const q: Record<string, number> = {};
  Object.assign(q, d, { z: 3 });
  console.log(q);
}
{
  enum E {
    A = "a",
    B = "b"
  }
  const r: Record<E, number> = {
    [E.A]: 1,
    [E.B]: 2
  };
  console.log(r[E.A]);
  const t: {
    [k: `x${string}`]: number;
  } = { xa: 1 };
  console.log(t.xa);
  const q: Record<`${"a" | "b"}-c`, number> = {
    "a-c": 1,
    "b-c": 2
  };
  console.log(q);
  type Id = string & {
    __b: 1;
  };
  const m: Record<Id, number> = {};
  m["z" as Id] = 1;
  console.log(m);
}
{
  const o = { a: 1 };
  console.log("a" in o, "b" in o);
  const arr = [1, 2];
  console.log(1 in arr, 5 in arr);
  class A {
    x = 1;
    m() {}
  }
  console.log("m" in new A(), "x" in new A());
  const m = new Map();
  console.log("size" in m);
  function f(x: {
    a: number;
  } | {
    b: string;
  }) {
    return "a" in x ? x.a : x.b;
  }
  console.log(f({ b: "q" }));
}
{
  const o: {
    a?: number;
    b: number;
  } = {
    a: 1,
    b: 2
  };
  delete o.a;
  console.log(o);
  const d: Record<string, number> = { x: 1 };
  delete d["x"];
  delete d.y;
  console.log(d);
  const a: any = { z: 1 };
  delete a.z;
  console.log(a);
}
{
  const a = [
    1,
    ,
    3
  ];
  console.log(a.length, a[1]);
}
{
  const a = new Array<{
    x: number;
  }>(3);
  console.log(a.length);
  const b = new Array<string>(2).fill("z");
  console.log(b);
  const c = new Array(3).fill(0);
  console.log(c);
  const d = Array(3);
  console.log(d.length);
  const e = Array.from({ length: 2 }, (_, i) => i);
  console.log(e);
  const s = new Array<string>(2);
  s[0] = "q";
  console.log(s[0]);
}
{
  let k: string;
  for (k in {
    a: 1,
    b: 2
  }) console.log(k);
  const o = { p: "" };
  for (o.p in { z: 1 }) console.log(o.p);
}
{
  const o = { p: 0 };
  for (o.p of [1, 2]) console.log(o.p);
  let a = 0, b = 0;
  for ([a, b] of [[1, 2]]) console.log(a, b);
  let c = 0;
  for ({c} of [{ c: 4 }]) console.log(c);
}
{
  const o = {
    a: 1,
    b: 2
  } as {
    a: number;
    b?: number;
  };
  delete o.b;
  console.log(o, "b" in o);
  const p: any = {
    x: 1,
    y: 2
  };
  delete p.x;
  console.log(p);
  const q = {
    a: 1,
    b: 2
  };
  delete (q as any).a;
  console.log(q);
}
{
  type U = {
    k: "a";
    x: number;
  } | {
    k: "b";
    y: string;
  };
  const us: U[] = [{
    k: "a",
    x: 1
  }, {
    k: "b",
    y: "s"
  }];
  const key: string = "x";
  console.log(us.map((u) => key in u));
  const kk: keyof any = "y";
  console.log(us.map((u) => kk in u));
  class K {
    z = 1;
    get g() {
      return 2;
    }
  }
  const mix: (K | Record<string, number>)[] = [new K(), { q: 1 }];
  for (const n of [
    "z",
    "g",
    "q",
    "nope"
  ]) console.log(n, mix.map((m) => n in m));
}
