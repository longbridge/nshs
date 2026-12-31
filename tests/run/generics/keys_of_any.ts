// Properties read by keys that are `any`, also in generic functions and methods.
{
  class P { x: number = 1; y: string = "q"; get<K extends keyof P>(k: K): P[K] { return this[k]; } }
  class R { x: number = 1; y: string = "q"; get<K extends "x" | "y">(k: K): R[K] { return this[k]; } }
  class T { x: number = 1; y: string = "q"; get<K extends "x" | "y">(k: K) { return this[k]; } }
  const p: any = new P(), r: any = new R(), t: any = new T();
  console.log(p.get("x"), r.get("x"), t.get("x"));
  const k: any = "y"; console.log(new P().get(k), new R().get(k), new T().get(k));
}
{
  class P { x: number = 1; y: string = "q"; m() { return 5; } }
  const p = new P();
  const k: any = "x";
  const v = p[k as keyof P];
  console.log(v);
  interface I { a: number; b: string }
  const i: I = { a: 1, b: "z" };
  function g<T, K extends keyof T>(o: T, k: K): T[K] { return o[k]; }
  console.log(g(i, k as any), g(i, ("b" as any)), g(p, k));
  function s<T, K extends keyof T>(o: T, k: K, v: T[K]) { o[k] = v; }
  s(i, "a" as any, 5); console.log(i);
  class Q<T> { constructor(public v: T) {} get<K extends keyof T>(k: K): T[K] { return this.v[k]; } set<K extends keyof T>(k: K, x: T[K]) { this.v[k] = x; } }
  const q: any = new Q(i); console.log(q.get("a"), q.get("b")); q.set("b", "new"); console.log(q.get("b"), i.b);
}
