// `f.call`, `f.apply` and `f.bind` of a value of one of several function
// types.
class Ev {
  constructor(readonly type: string) {}
}
type Listener = ((e: any) => void) | ((e: Ev) => void) | { handle(e: Ev): void };
class Target {
  list: Listener[] = [];
  fire(e: Ev) {
    for (const f of this.list) {
      if (typeof f === "function") f.call(this, e);
      else f.handle(e);
    }
  }
}
const t = new Target();
t.list.push((e: Ev) => console.log("arrow", e.type));
t.list.push(function (this: any, e: any) {
  console.log("function", this === t, e.type);
});
t.list.push({
  handle(e) {
    console.log("object", e.type);
  },
});
t.fire(new Ev("x"));

type Shown = ((a: number, b?: number) => number) | ((a: number, b?: number) => string);
// (Its parameters are typed by either.)
const all: Shown[] = [(a, b = 1) => a + b, (a) => `${a}!`];
for (const f of all) console.log(f(1), f(1, 5));

type Either = ((a: number, b: number) => string) | ((a: any, b: number) => string);
const either: Either[] = [(a: number, b: number) => `${a + b}`, (a: any, b: number) => `${a}!${b}`];
let evaluated = 0;
const next = () => ++evaluated;
for (const f of either) {
  console.log(f.call(null, next(), 1), f.apply(undefined, [next(), 5]), f.bind(null, next())(6));
}
console.log(evaluated);
