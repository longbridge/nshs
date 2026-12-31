// Methods every value has, on unions, type parameters and `object`.
{
  class B { toString() { return "B!"; } }
  function f(x: number | string | Date | bigint | B | boolean) { console.log(x.toString()); console.log(x.valueOf() === x); }
  f(1); f("a"); f(5n); f(new B()); f(true); f(new Date(0));
  function g(x: number | string) { console.log(x.toString(), x.valueOf()); } g(1);
  function h<T>(x: T & {}) { console.log(x.toString(), x.toLocaleString()); } h(1000); h("a"); h([1000]); h({}); h(new Date(0)); h(7000n);
}
{
  function f(x: number | string) { console.log(x.toLocaleString()); } f(1);
}
{
  const ob: object = { a: 1 }; console.log(ob.toString(), ob.hasOwnProperty("a"));
  class Q { x = 1; toString() { return "Q!"; } }
  const q: object = new Q(); console.log(q.toString(), q.toLocaleString(), q.hasOwnProperty("x"), q.hasOwnProperty("toString"), `${q}`);
  const l: object = [1, 2, 1000]; console.log(l.toString(), l.toLocaleString());
  const m: object = new Map([[1, 2]]); console.log(m.toString()); const f: object = () => 1; console.log(typeof f.toString());
}
