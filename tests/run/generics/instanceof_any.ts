// A value of unknown type narrowed to a generic class (instanceof, a type
// predicate, as) is an instance with any type arguments.
class Box<T> {
  constructor(public v: T) {}
  get(): T {
    return this.v;
  }
}
class Sub<T> extends Box<T> {
  extra = 1;
}
function f(x: unknown) {
  if (x instanceof Box) {
    console.log(x.v, x.get());
    const s: string = x.get();
    return s;
  }
  return "no";
}
console.log(f(new Box("a")), f(new Sub("b")), f(3));
function g(x: string | Box<number>) {
  return x instanceof Box ? x.v + 1 : x.length;
}
console.log(g("abc"), g(new Box(4)));
function m(x: unknown) {
  if (x instanceof Map) {
    return x.size + ":" + [...x.values()].join() + [...x.keys()].join();
  }
  if (x instanceof Set) {
    return "set" + x.has(1);
  }
  if (x instanceof Array) return "arr";
  return 0;
}
console.log(m(new Map([["k", 1]])), m(new Set([1])), m([1, 2]), m(new Map([[1, "x"]])));
function a(x: any) {
  return x instanceof Box ? x.get() : x instanceof Promise ? "promise" : "other";
}
console.log(a(new Box([1])), a(Promise.resolve(1)), a({}));
export {};
{
  class Empty<T> {
    items: T[] = [];
  }
  const e = new Empty<number>();
  e.items.push(1);
  console.log(e);
  class Pair<A, B> {
    constructor(
      readonly a: A,
      readonly b: B,
    ) {}
  }
  class Named<B> extends Pair<string, B> {
    name() {
      return this.a + this.b;
    }
  }
  console.log(new Named("k", 1).name(), new Named("k", true).b);
  const f: unknown = () => 1;
  console.log(f instanceof Function, f instanceof Array, [] instanceof Array);
}
