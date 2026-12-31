// Generic static methods called through a class that is an `any` value.
class C {
  static n = 0;
  static id<T>(x: T): T { C.n++; return x; }
  static all<T, U = string>(x: T, ...ys: U[]): [T, number] { return [x, ys.length]; }
  static opt<T>(x?: T): T | undefined { return x; }
  static self<T>(x: T): unknown { const me: any = C; return me.id(x); }
}
class D extends C {
  static more<T extends object>(o: T): string[] { return Object.keys(o); }
}
const c: any = C;
console.log(c.id(4), c.id("s"), c.id({ a: 1 }), c.all(1), c.all("x", 2, 3), c.opt(), c.opt(5), c.self(9), C.n);
const d: any = D;
console.log(d.id(true), d.more({ q: 1, r: 2 }), typeof d.id, d.id.name);
const f = c.id;
console.log(f(3), [1, 2].map(c.id), "id" in c, Object.keys(c));
for (const k of [C, D] as any[]) console.log(k.name, k.id(k.name));
const g: Function = C.id;
console.log(g(8));
