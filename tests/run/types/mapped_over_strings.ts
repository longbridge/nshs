// Mapped types over all strings and numbers.
export {};
type M = { [K in string]: number };
const m: M = { a: 1 };
m.b = 2;
console.log(m);
type N = { [K in `on${string}`]?: () => void };
const n: N = { onA: () => console.log("A") };
n.onA?.();
type U = { [K in string | "z"]: boolean };
const u: U = {
  q: true,
  z: false
};
console.log(u);
type G<K extends string> = { [P in K]: number };
const g2: G<string> = { a: 1 };
console.log(g2.a);
type D = { [K in number]: string };
const d: D = { 1: "x" };
console.log(d[1]);
class Box<T> {
  constructor(public v: T) {}
}
const B2 = Box;
console.log(new B2(3).v, new B2("s").v);
const mkBox = <T>(C: typeof Box, v: T) => new C(v);
console.log(mkBox(Box, 4).v);
{
  type M = { [K in string]: number };
  const m: M = { a: 1 };
  m.b = 2;
  console.log(m);
}
{
  type N = { [K in `on${string}`]?: () => void };
  const n: N = { onA: () => console.log("A") };
  n.onA?.();
}
{
  type U = { [K in string | "z"]: boolean };
  const u: U = {
    q: true,
    z: false
  };
  console.log(u);
  type G<K extends string> = { [P in K]: number };
  const g2: G<string> = { a: 1 };
  console.log(g2.a);
}
{
  type D = { [K in number]: string };
  const d: D = { 1: "x" };
  console.log(d[1]);
}
{
  type G<T> = { [K in keyof T as `get${Capitalize<string & K>}`]: () => T[K] };
  const g: G<{
    name: string;
    age: number;
  }> = {
    getName: () => "n",
    getAge: () => 3
  };
  console.log(g.getName(), g.getAge());
  type NoId<T> = { [K in keyof T as Exclude<K, "id">]: T[K] };
  const x: NoId<{
    id: 1;
    v: 2;
  }> = { v: 2 };
  console.log(x);
}
{
  type M = { [K in "a" | "b"]? };
  console.log(1);
}
