// The static members of a generic class are made once.
let n = 0;
class Box<T> {
  static id = ++n;
  static all: string[] = ["b", "a"].map((x) => x + "!").sort((x, y) => x < y ? -1 : 1);
  static pairs = new Map<string, number>([["a", 1]]);
  static done = Promise.resolve(3).then((x) => [x]);
  static { console.log("block"); }
  constructor(public v: T) {}
  static of<T>(v: T) { return new this<T>(v); }
}
const B = Box;
console.log(B.all, Box.all, B.id);
console.log(B.pairs.get("a"));
const C = Box<number>;
console.log(new C(4).v, C.all, C.id, n);
class Sub extends Box<string> { static extra = Sub.all.length; }
console.log(Sub.extra, Sub.all, Sub.id);
const D: any = Sub;
console.log(D.all, D.extra, D.id, n);
const E2: any = C;
console.log(E2.all, E2.id, n);
E2.done.then((x: number[]) => console.log(x));
console.log(Box.of("q").v);
