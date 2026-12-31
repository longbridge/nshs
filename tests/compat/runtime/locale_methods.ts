// toLocaleString, toLocaleUpperCase and toLocaleLowerCase with a locale and options, of all kinds of
// values, also through types that do not have the method.
{
  console.log("I".toLocaleLowerCase(), "i".toLocaleUpperCase());
  console.log("ß".toLocaleUpperCase("de"));
  console.log("I".toLocaleLowerCase("en-US"), "i".toLocaleUpperCase(["en", "de"]));
  console.log((1234567n).toLocaleString("en-US"), (1234567n).toLocaleString(), (-1234567890123n).toLocaleString("en-US"));
  console.log([1234.5, new Date(0)].toLocaleString());
  console.log([1234.5, 2000].toLocaleString("en-US"));
  console.log([1234.5, 2000].toLocaleString("en-US", { minimumFractionDigits: 2 }));
  const o = { a: 1 };
  console.log(o.toLocaleString());
  console.log("abc".toLocaleString());
  console.log([1234567n, 1n].toLocaleString());
  console.log([null, undefined, "a", true, 1e6].toLocaleString());
  console.log(new Date(0).toLocaleString("en-US", { timeZone: "UTC" }));
  console.log([new Date(0)].toLocaleString("en-US", { timeZone: "UTC" }));
  console.log(true.toLocaleString());
  const m: Array<string>= ["b","a"]; console.log(m.map(x => x.toLocaleUpperCase()), m.map(x => x.toLocaleUpperCase("en")));
  console.log(new Float64Array([1234.5, 2]).toLocaleString(), new Uint32Array([12345, 2]).toLocaleString("en-US"));
}
{
  const f: (this: string, l?: string | string[]) => string = String.prototype.toLocaleUpperCase;
  console.log(f.call("abc", "en"));
  class A { toLocaleString() { return "A!"; } }
  console.log([new A(), new A()].toLocaleString());
  class B { toString() { return "B!"; } }
  console.log(new B().toLocaleString(), [new B()].toLocaleString());
  const n: [number, string] = [1e6, "x"];
  console.log(n.toLocaleString());
  function g<T>(xs: T[]) { return xs.toLocaleString(); }
  console.log(g([1e6]), g(["a"]), g([new Date(0)]), g([[1e6, 2e6], [3]]));
  const a: any = 1234567; console.log(a.toLocaleString("en-US"), a.toLocaleString());
  const d: any = [1234567, "a"]; console.log(d.toLocaleString());
  const s: any = "abc"; console.log(s.toLocaleUpperCase("en"));
  const b: any = 1234567n; console.log(b.toLocaleString("en-US"));
  let u: number | string | bigint = 5000 as number | string | bigint; console.log(u.toLocaleString());
}
{
  class Q { toLocaleString() { return "Q"; } }
  class R { toString() { return "R!"; } }
  function h<T>(x: T & {}) { return x.toLocaleString(); }
  console.log(h(new Q()), h(new R()), h(1000), h(new Uint16Array([1000, 2])), h({ toLocaleString: () => "own" }), h([1000, new Q()]), h(new Date(0)));
  const o: Object = 1234; console.log(o.toLocaleString(), o.toString());
  const e: {} = 5678n; console.log(e.toLocaleString());
  const ob: object = new Q(); console.log(ob.toLocaleString());
  interface Named { name: string }
  class W { name = "w"; toLocaleString() { return "W!"; } }
  const n: Named = new W(); console.log(n.toLocaleString());
  const d: { a: number } = { a: 1 }; console.log(d.toLocaleString());
  const da: {} = new Date(0); console.log(da.toLocaleString());
  const nu: any = null; try { nu.toLocaleString(); } catch (e) { console.log(e instanceof TypeError); }
  console.log(true.toLocaleString(), "x".toLocaleString());
}
