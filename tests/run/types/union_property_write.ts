// Writing a property through a union of object types: the write goes to the
// member the value is.
type U = { kind: "a"; x: number; s?: string } | { kind: "b"; x: number; t: string };
function w(u: U) {
  u.x = 5;
  u.x += 1;
  u.x++;
  return u.x;
}
const u: U = { kind: "b", x: 1, t: "t" };
console.log(w(u), u);
class A {
  v = 1;
  n: string | null = null;
}
class B {
  v = 2;
  n: string | null = "b";
}
const ab: A | B = Math.random() > 2 ? new A() : new B();
ab.v = 9;
ab.n = "z";
console.log(ab);
const o: any = { a: 1, b: 2, c: "x" };
