// `Reflect`: what it takes and gives, and what of it there is not.
class A {
  n = 1;
}
class B {}
const o = { a: 1 };
const wrong: string = Reflect.get(o, "a");
const called: number = Reflect.apply((x: string) => x, undefined, ["a"]);
Reflect.has(1, "a");
Reflect.get(o, "a", o);
Reflect.construct(A, [], B);
