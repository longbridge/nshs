// What the standard library keeps in its objects is no property of them.
class Failure extends Error {
  code = 5;
  constructor(message: string) {
    super(message);
    this.name = "Failure";
  }
}
class Tagged extends Map<string, number> {
  tag = "t";
}
const failure = new Failure("x");
console.log(JSON.stringify(failure), Object.keys(failure), Object.entries(failure));
for (const k in failure) console.log(k);
const plain = new Error("a", { cause: 1 });
console.log(Object.keys(plain), JSON.stringify({ plain }));
plain.name = "Q";
console.log(Object.keys(plain), JSON.stringify(plain));
console.log(JSON.stringify(new Tagged([["a", 1]])), Object.keys(new Tagged()));
const all = {
  map: new Map([[1, 2]]),
  set: new Set([1]),
  weak: new WeakMap<object, number>(),
  re: /a/g,
  promise: Promise.resolve(1),
  bytes: new Uint8Array([1, 2]),
  buffer: new ArrayBuffer(2),
};
console.log(JSON.stringify(all));
console.log({ ...new Map([[1, 2]]) }, Object.keys(new Uint8Array(2)));
const several = new AggregateError([new Error("q"), 5], "agg");
console.log(several.errors.length, several.errors[1], Object.keys(several));
