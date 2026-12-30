// Values that are not of the type they are declared with (parsed JSON, `any`): seen as they are.

// Default of literals.
{
  type S = "a" | "b"; function f(s: S): string { switch (s) { case "a": return "A"; case "b": return "B"; default: return "other " + s; } } const o = JSON.parse('{"s":"zz"}') as { s: S }; console.log(f(o.s), f("a")); function g(s: S) { if (s === "a") return 1; if (s === "b") return 2; const never: never = s; return "unexpected " + never; } console.log(g(o.s), g("b"));
}

// Default of union.
{
  type M = { k: "a"; v: number } | { k: "b"; v: string }; const m = JSON.parse('{"k":"zz","v":1}') as M; switch (m.k) { case "a": console.log("a"); break; case "b": console.log("b"); break; default: console.log("other", (m as any).k, m, JSON.stringify(m)); }
}

// Reducer default.
{
  type A = { type: "inc" } | { type: "set"; v: number }; function red(s: number, a: A): number { switch (a.type) { case "inc": return s + 1; case "set": return a.v; default: return s; } } console.log(red(1, { type: "inc" }), red(1, { type: "nope" } as any), red(1, JSON.parse('{"type":"x"}')));
}

// AssertNever.
{
  function assertNever(x: never): never { throw new Error("unexpected " + JSON.stringify(x)); } type A = { t: "a" } | { t: "b" }; function h(a: A) { switch (a.t) { case "a": return 1; case "b": return 2; default: return assertNever(a); } } try { h({ t: "c" } as any); } catch (e) { console.log((e as Error).message); }
}

// Predicates.
{
  const xs: any[] = [{ a: 1 }, { a: 0 }, {}, { a: "x" }]; console.log(xs.filter((x) => x.a), xs.some((x) => x.a), xs.every((x) => x), xs.find((x) => x.a === "x"), xs.findIndex((x) => x.a), xs.findLast((x) => x.a), ["a", "", "b"].filter((x) => x), [1, 0].filter(Boolean), [1, 2, 3].filter((x) => x % 2), ["a", "b"].some((x) => x.length));
}

// Typeof guards of parsed.
{
  const o = JSON.parse('{"port":"abc","host":5,"on":"yes","d":"2020-01-01"}') as { port: number; host: string; on: boolean; d: Date; x?: number }; if (typeof o.port !== "number") console.log("bad port", o.port); if (typeof o.host !== "string") console.log("bad host", `${o.host}`); console.log(typeof o.on, new Date(o.d).getTime(), typeof o.d === "string", o.d instanceof Date, JSON.stringify(o.port), Array.isArray(o.d), typeof o.x, Number(o.port), String(o.d));
}

// Predicate functions.
{
  function flag(x: any): any { return x.a; } const xs: any[] = [{ a: 1 }, { a: 0 }]; console.log(xs.filter(flag), xs.some(flag), xs.find(flag), xs.every(flag)); const isS = (x: any): x is string => typeof x === "string"; const m: (string | number)[] = [1, "a"]; console.log(m.filter(isS)[0].toUpperCase(), m.filter((x) => typeof x === "string")[0].toUpperCase(), m.filter(Boolean).length); const h: { cb: (x: any) => boolean } = { cb: (x) => x.a }; console.log(h.cb({ a: 1 }) ? "y" : "n");
}

// Typeof validate.
{
  interface Cfg { port: number; host: string; on: boolean; tags: string[]; d: Date; n: { x: number } } const o = JSON.parse('{"port":"abc","host":5,"on":"yes","tags":"t","d":"2020","n":3}') as Cfg; console.log(typeof o.port, typeof o.host, typeof o.on, typeof o.tags, typeof o.d, typeof o.n, Array.isArray(o.tags), o.d instanceof Date); if (typeof o.port !== "number") console.log("bad port", o.port);
}

// Typeof missing.
{
  interface Cfg { port: number; host: string; list: string[]; f?: number } const o = JSON.parse('{}') as Cfg; console.log(typeof o.port, typeof o.host, o.host === undefined, o.list == null, o.port === undefined, o.f ?? 3, o.port ?? 4); if (!o.host) console.log("no host");
}

// Print mismatched.
{
  interface Cfg { port: number; host: string } const o = JSON.parse('{"port":"80","host":null}') as Cfg; console.log(o.port, o.host, `${o.port}|${o.host}`, String(o.port), "p" + o.port, JSON.stringify(o.port), o);
}

// Class assign.
{
  class P { x = 1; y = "q"; constructor(o?: Partial<P>) { Object.assign(this, o); } } const p = Object.assign(new P(), JSON.parse('{"x":4,"z":1}')); console.log(p, p.x, new P({ y: "w" }));
}

// Union discriminate wrong.
{
  type M = { k: "a"; v: number } | { k: "b"; v: string }; const m = JSON.parse('{"k":"zz","v":true}') as M; switch (m.k) { case "a": console.log("a"); break; case "b": console.log("b"); break; default: console.log("other", (m as any).k, m); }
}
