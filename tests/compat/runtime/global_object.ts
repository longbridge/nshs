export {};

// The globals by name, some known only when it runs.
{
  const g = globalThis as any;
  console.log(typeof g.setTimeout, typeof g["Map"], "Map" in globalThis, "nope" in globalThis, "setTimeout" in g, "nope" in g);
  const k = ["setTimeout", "Math", "JSON", "nope"][Math.floor(0.5)];
  console.log(typeof g[k], g.setTimeout === setTimeout, (globalThis as any).setTimeout === setTimeout);
  function f(o: any) { return [typeof o.parseInt, typeof o.isNaN, typeof o.Math, typeof o.JSON, typeof o.Date, typeof o.nothing]; }
  console.log(f(globalThis), typeof (globalThis as any).crypto?.nothing);
  let root: any = globalThis;
  console.log(root.parseInt("12px"), root.Math.max(1, 5), new root.Date(5).getTime(), root.Date.UTC(2020, 0, 1));
  console.log(new root.Map([["a", 1]]).get("a"), new root.Set([1, 1, 2]).size, root.Array.isArray([]), root.Object.keys({ x: 1 }));
  console.log(root.NaN, root.Infinity, root.undefined, root.globalThis === globalThis, root.globalThis === root);
  console.log(root.Math === Math, root.Date === Date, root.Error === Error, root.Promise === Promise, root.String === String);
  const e = new root.TypeError("bad"); console.log(e instanceof TypeError, e.message);
  root.mine = 5; console.log((globalThis as any).mine, g.mine, root["mine"], "mine" in globalThis);
  delete root.mine; console.log(g.mine, "mine" in globalThis);
  const { setTimeout: later, parseFloat: pf } = globalThis as any;
  console.log(typeof later, pf("1.5x"));
  for (const name of ["parseInt", "URLL", "Boolean"]) console.log(name, typeof (globalThis as any)[name]);
  console.log(Object.getOwnPropertyNames(globalThis).includes("Map"), Object.keys(globalThis).includes("Map"), Object.keys(globalThis).includes("setTimeout"));
  function local() { const parseInt = (s: string) => 7; return [parseInt("1"), globalThis.parseInt("1"), (globalThis as any)["parseInt"]("2")]; }
  console.log(local());
  const Mx = globalThis.Math; console.log(Mx.abs(-1), Mx === Math);
  console.log(typeof globalThis["parseInt"], globalThis["Math"]["abs"](-3));
}

// All of them.
{
  const names = Object.getOwnPropertyNames(globalThis); const g = globalThis as any;
  console.log(["Map", "Set", "Symbol", "Intl", "Atomics", "Proxy2", "Reflect2", "Uint8Array", "Promise", "NaN", "undefined"].map((n) => names.includes(n)));
  const bad = names.filter((n) => typeof g[n] === "undefined" && n !== "undefined"); console.log(bad);
  console.log(typeof g.Intl, typeof g.escape, g.encodeURIComponent("a b"), typeof g.Float64Array);
}

// The built-in classes and namespaces as values.
{
  const P: any = Promise;
  P.resolve(4).then((v: any) => console.log("p", v));
  const J: any = JSON;
  console.log(J.stringify({ a: 1 }), J.parse("[1,2]"), typeof J, J === JSON);
  const S: any = String; console.log(S.fromCharCode(65), S(5), typeof S);
  const N: any = Number; console.log(N.isInteger(4), N("5"), N.MAX_SAFE_INTEGER, N.parseFloat("1.5"));
  const Sy: any = Symbol; console.log(typeof Sy.iterator, Sy.iterator === Symbol.iterator, typeof Sy);
  const O: any = Object; console.log(O.keys({ q: 1 }), O.entries({ q: 1 }), O.assign({ a: 1 }, { b: 2 }));
  const D: any = Date; console.log(D.UTC(2020, 0), new D(0).getTime());
  const M: any = Math; console.log(M.max(1, 2, 3), M.PI, M.max(), M.hypot(3, 4));
  const Ar: any = Array; console.log(Ar.from([1, 2]), Ar.of(1, 2), Ar.isArray([]), Ar.from({ length: 2 }, (_: any, i: number) => i));
  const U: any = Uint8Array; console.log(new U(3).length, new U([1, 2]), U.from([1, 2]));
  const E: any = Error; console.log(new E("x").message, new E("x") instanceof Error);
  const R: any = RegExp; console.log(new R("a+", "g").test("caa"));
}

// `Object` and `Array` as values.
{
  const O: any = Object; const A: any = Array;
  console.log(typeof O, typeof A, typeof Object, typeof Array);
  try { console.log(new A(3).length); } catch (e) { console.log("E1", String(e)); }
  try { console.log(A(1, 2)); } catch (e) { console.log("E2", String(e)); }
  try { console.log([] instanceof A); } catch (e) { console.log("E3", String(e)); }
  try { console.log(O({ a: 1 })); } catch (e) { console.log("E4", String(e)); }
  try { console.log(new O()); } catch (e) { console.log("E5", String(e)); }
  try { console.log({} instanceof O); } catch (e) { console.log("E6", String(e)); }
  try { console.log(O.name, A.name); } catch (e) { console.log("E8", String(e)); }
  try { console.log(O.prototype.toString.call([])); } catch (e) { console.log("E9", String(e)); }
}
