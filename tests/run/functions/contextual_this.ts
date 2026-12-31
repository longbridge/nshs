// `this` of a function expression, of the type the function is given to.
type Handler = (this: { n: number }, k: number) => number;
const h: Handler = function (k) { return this.n + k; };
console.log(h.call({ n: 1 }, 2));
const o = { n: 4, h };
console.log(o.h(1));
function run(f: (this: { s: string }) => void) { f.call({ s: "ok" }); }
run(function () {
  console.log(this.s.toUpperCase());
  const inner = () => this.s;
  console.log(inner());
});
