// Properties that are not enumerable: which functions list them.
{
  const o: any = { a: 1 };
  Object.defineProperty(o, "hid", { value: 1, enumerable: false }); Object.defineProperty(o, "vis", { value: 2, enumerable: true }); o.b = 3;
  console.log(Object.keys(o), Object.getOwnPropertyNames(o), o.propertyIsEnumerable("hid"), o.propertyIsEnumerable("vis"), o.hasOwnProperty("hid"), JSON.stringify(o));
  console.log(Object.getOwnPropertyDescriptor(o, "vis")?.enumerable, Object.getOwnPropertyDescriptor(o, "hid")?.enumerable);
  console.log(Object.getOwnPropertyNames([1, 2]), Object.getOwnPropertyNames({ x: 1, y: 2 }));
  const s = Symbol("s"); const p: any = { [s]: 1, z: 1 }; Object.defineProperty(p, Symbol("t"), { value: 1, enumerable: false });
  console.log(Object.getOwnPropertyNames(p), Object.getOwnPropertySymbols(p).length);
  const arr: any = [1, 2]; arr.extra = "e"; console.log(Object.keys(arr), JSON.stringify(arr)); for (const k in arr) console.log(k);
  const m = "abc".match(/b/)!; console.log(m[0], m.index);
  class A { x = 1; } const a: any = new A(); a.y = 2; Object.defineProperty(a, "h", { value: 3 }); console.log(Object.keys(a), Object.getOwnPropertyNames(a), a.h, Object.entries(a));
  function f() {} f.q = 1; Object.defineProperty(f, "w", { value: 3, enumerable: true }); console.log(Object.keys(f));
}
{
  function make() { const o: any = { [Symbol("a")]: 1, [Symbol()]: 2, [Symbol("")]: 3, z: 1 }; o[Symbol("x:y")] = 4; return o; }
  const o = make(); let junk: unknown[] = []; for (let i = 0; i < 2000; i++) { junk.push({ i, s: "s" + i }); if (junk.length > 1000) junk = []; }
  const syms = Object.getOwnPropertySymbols(o); console.log(syms.map((s) => s.description), syms.map(String), syms.map((s) => o[s]));
  console.log(Object.getOwnPropertySymbols(o)[0] === syms[0], new Set(syms).size, Symbol.for("q").description, Object.getOwnPropertySymbols({ [Symbol.for("q")]: 1, [Symbol.iterator]: 2 }).map(String));
}
