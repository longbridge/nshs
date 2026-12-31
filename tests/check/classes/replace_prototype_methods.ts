// What of a prototype can be replaced: methods the class declares itself.
class A {
  one(x: number): number { return x; }
  each<T>(x: T): T { return x; }
  get size(): number { return 1; }
}
class B extends A {}
class Box<T> { get(): T | undefined { return undefined; } }
A.prototype.one = function (x) { return x + this.size; };
A.prototype.one = (x: string) => 1;
A.prototype.each = (x) => x;
B.prototype.one = (x) => x;
Box.prototype.get = () => undefined;
A.prototype.one = function () { return "a"; };
