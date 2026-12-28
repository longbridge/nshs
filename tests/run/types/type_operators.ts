// Operators on types.
export {};
const o = { a: { b: 1 } };
type T = typeof o.a.b;
const x: T = 3;
type E = (typeof o)["a"];
const e: E = { b: 2 };
console.log(x, e);
{
  class A {
    x = 1;
    f() {
      type T = typeof this.x;
      const y: T = 3;
      return y;
    }
  }
  console.log(new A().f());
}
type El<T> = T extends (infer U)[] ? U : never;
type Ret<T> = T extends (...a: infer A) => infer R ? [A, R] : never;
const a: El<string[]> = "x";
const b: Ret<(x: number) => string> = [[1], "r"];
type Str<T> = T extends `${infer A}-${infer B}` ? [A, B] : never;
const c: Str<"p-q"> = ["p", "q"];
console.log(a, b, c);
type Aw = Awaited<Promise<Promise<number>>>;
const d: Aw = 3;
console.log(d);
{
  type A = {
    a: number;
    b: string;
  }[];
  type E = A[number];
  type L = A["length"];
  type T = [number, string];
  type T1 = T[1];
  type S = string["length"];
  type P = Promise<number>["then"];
  type K = Map<string, number>["get"];
  const e: E = {
    a: 1,
    b: "x"
  };
  const l: L = 3;
  const t: T1 = "s";
  const n: S = 4;
  console.log(e, l, t, n);
}
{
  type A = {
    a: number;
  };
  type B = {
    b: string;
  };
  const x: A & B = {
    a: 1,
    b: "x"
  };
  interface C extends A, B {
    c: boolean;
  }
  const c: C = {
    ...x,
    c: true
  };
  console.log(c);
  function m<
    T extends object,
    U extends object
  >(t: T, u: U): T & U {
    return {
      ...t,
      ...u
    };
  }
  const z = m({ q: 1 }, { w: 2 });
  console.log(z.q + z.w);
}
{
  const c = {
    a: 1,
    b: "x"
  } satisfies Record<string, number | string>;
  console.log(c.a.toFixed(1), c.b.length);
  const d = <const>["a", "b"];
  type D = (typeof d)[number];
  const e: D = "a";
  console.log(e);
}
{
  type Split<
    S extends string,
    D extends string
  > = S extends `${infer H}${D}${infer T}` ? [H, ...Split<T, D>] : [S];
  const a: Split<"a.b.c", "."> = [
    "a",
    "b",
    "c"
  ];
  console.log(a);
  type Num<S> = S extends `n${infer N extends number}` ? N : never;
  const n: Num<"n12"> = 12;
  console.log(n);
  type First<S> = S extends `${infer C}${infer R}` ? [C, R] : never;
  const f: First<"xyz"> = ["x", "yz"];
  console.log(f);
  type Camel<S extends string> = S extends `${infer H}_${infer T}` ? `${H}${Capitalize<Camel<T>>}` : S;
  const c: Camel<"foo_bar_baz"> = "fooBarBaz";
  console.log(c);
  type Params<P extends string> = P extends `${string}:${infer N}/${infer R}` ? N | Params<`/${R}`> : P extends `${string}:${infer N}` ? N : never;
  const p: { [K in Params<"/users/:id/posts/:post">]: string } = {
    id: "1",
    post: "2"
  };
  console.log(p.id, p.post);
}
{
  function tag(s: TemplateStringsArray, ...v: unknown[]) {
    return s.raw.join("|") + v.join(",");
  }
  console.log(tag`a${1}\n${"x"}b`, String.raw`\u${1}`);
  const o = { t: tag };
  console.log(o.t`q`);
}
