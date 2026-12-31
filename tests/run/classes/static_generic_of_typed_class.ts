// Generic static methods of a class that is a value of type `typeof C`.
class C {
  static id<T>(x: T): T { return x; }
  static two<T, U>(a: T, b: U): [T, U] { return [a, b]; }
}
class D extends C {
  static id<T>(x: T): T { console.log("D"); return x; }
}
const c = C;
console.log(c.id(4) + 1, c.id("s").length, c.two(1, "x"));
function twice(k: typeof C) { return k.id(1) + k.id<number>(2); }
console.log(twice(C), twice(D));
const all: Record<string, typeof C> = { C, D };
console.log(all.D.id([1, 2]).map((x) => x + 1));

class Box<T> {
  constructor(public v: T) {}
  static of<T>(v: T) { return new this<T>(v); }
}
class Sub extends Box<string> {}
const sub: any = Sub, box: any = Box, numbers: any = Box<number>;
console.log(sub.of("q").v, sub.of("q") instanceof Sub, box.of(1), numbers.of(5));
