// `typeof x === "bigint"` on `unknown`; `-x` and `~x` of a number or a bigint.
{
  function f(x: unknown) { if (typeof x === "bigint") return x + 1n; return typeof x; }
  console.log(f(5n), f(5));
  function g(x: unknown) { return typeof x === "bigint" ? h(x) : "no"; }
  function h(x: number | bigint) { return String(x) + typeof x; }
  console.log(g(5n), g(5));
}
{
  function neg(x: number | bigint) { return -x; }
  console.log(neg(1), neg(2n), neg(-3n));
  function ops(x: number | bigint) { return [x < 0, x > 5, `${x}`, typeof x, x == 2, -x, ~x]; }
  console.log(ops(1), ops(2n), ops(-7n));
  class V { constructor(public v: number | bigint) {} neg() { return -this.v; } } console.log(new V(4n).neg(), new V(3).neg());
}
