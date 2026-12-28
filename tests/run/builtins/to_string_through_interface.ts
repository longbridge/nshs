// `String(x)` of an interface's value calls the `toString()` of its class.
interface Shape {
  readonly name: string;
}
class Sq implements Shape {
  constructor(readonly name: string) {}
  toString() {
    return "Sq " + this.name;
  }
}
class Plain implements Shape {
  constructor(readonly name: string) {}
}
const all: Shape[] = [new Sq("a"), new Plain("b"), { name: "c" }];
console.log(all.map((s) => `${s}`).join(), String(all[0]), "" + all[1]);
