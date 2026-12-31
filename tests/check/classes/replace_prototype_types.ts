// What takes the place of a method has its type.
class A {
  n = 1;
  one(x: number): number { return x; }
}
A.prototype.one = function (x) { return x + this.n; };
A.prototype.one = (x: string) => 1;
A.prototype.one = function () { return "a"; };
A.prototype.one = function (x) { return this.missing; };
