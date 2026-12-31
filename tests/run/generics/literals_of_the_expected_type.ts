// Array and object literals given to a generic function whose result is
// expected to be of a wider type.
const p: Promise<Record<string, number>> = Promise.resolve({ a: 1 });
p.then((x) => { x.b = 2; console.log(x); });
const q: Promise<{ a?: number; b: string | number }> = Promise.resolve({ b: "x" });
q.then((x) => { x.a = 1; x.b = 3; console.log(x); });
const r: Promise<(number | string)[]> = Promise.resolve([1]);
r.then((x) => { x.push("a"); console.log(x); });

class Box<T> {
  constructor(public v: T) {}
  static of<T>(v: T): Box<T> { return new Box<T>(v); }
  static un<T>(v: T | Box<T>): Box<T> { return v instanceof Box ? v : new Box<T>(v); }
}
function box<T>(v: T): Box<T> { return new Box<T>(v); }
function joined<T>(a: T[], b: T[]): T[] { return a.concat(b); }
const b1: Box<(number | string)[]> = box([1]);
b1.v.push("a");
const b2: Box<Record<string, number>> = Box.un({ a: 1 });
b2.v.z = 3;
const b3: Box<Record<string, number | string>[]> = Box.of([{ a: 1 }, { b: 2 }]);
b3.v[0].c = "s";
console.log(b1, b2, b3.v);
const xs: (number | string)[] = joined([1], [2]);
xs.push("k");
const own = [1];
const ys: (number | string)[] = joined(own, [2]);
console.log(xs, ys);

// Lambdas in an array, whose parameters other arguments give.
const each = <T,>(xs: T[], fs: ((x: T) => T)[]) => xs.map((x) => fs.reduce((a, f) => f(a), x));
console.log(each([1, 2], [(x) => x + 1, (x) => x * 2]), each(["a"], [(x) => x.toUpperCase()]));
