function make(n: number) { return { get: () => n, list: ["a"] }; }
function app() {
  const image = make(4);
  const add = (log: typeof image, line: string) => log.list.push(line) + log.get();
  function inner(x: typeof image) { return x.get(); }
  return add(image, "b") + inner(image);
}
console.log(app());
// A hoisted function whose parameter has the type of a variable below it.
function hoisted() {
  const box = { get: () => 4 };
  function inner(x: typeof box): number { return x.get(); }
  return inner(box);
}
console.log(hoisted());
