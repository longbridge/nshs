// `JSON.parse` into declared types, revivers, dates.

// Cast identity.
{
  interface T { n: number; s?: string } const o: any = { n: 1, extra: 2 }; const t = o as T; t.n = 5; console.log(o, t === o, JSON.stringify(t));
}

// Cast alias.
{
  type T = { n: number }; const o: any = { n: 1, extra: 2 }; const t: T = o; t.n = 5; console.log(o, t === o, JSON.stringify(t));
}

// Cast nested.
{
  type T = { p: { q: number }[] }; const o: any = { p: [{ q: 1 }] }; const t: T = o; t.p[0].q = 7; t.p.push({ q: 2 }); console.log(o);
}

// Cast null number.
{
  type T = { n: number; m: string }; const o: any = { n: null }; const t: T = o; console.log(t.n === null); console.log(t.n); console.log(t.m === undefined, t.m);
}

// Parse null number.
{
  type T = { n: number; m: string }; const t: T = JSON.parse('{"n":null}'); console.log(t.n === null, t.m === undefined, t);
}

// Parse extra.
{
  type T = { n: number }; const t: T = JSON.parse('{"n":1,"x":2}'); console.log(t, JSON.stringify(t), Object.keys(t));
}

// Parse date fn.
{
  interface T { d: Date; n: number; f?: () => void; m?: Map<string, number> } const t: T = JSON.parse('{"n":1,"d":"2020-01-01"}'); console.log(t.n, new Date(t.d).getTime());
}

// Parse array elem null.
{
  const a: number[] = JSON.parse("[1,null,2]"); console.log(a.length, a[0]); console.log(a);
}

// Parse whole null.
{
  const t = JSON.parse("null") as { a: number }; console.log(t === null, t);
}

// Parse literal union outside.
{
  type S = { s: "a" | "b" }; const t: S = JSON.parse('{"s":"zz"}'); console.log(t.s, t); switch (t.s) { case "a": console.log("a"); break; default: console.log("other"); }
}

// Parse optional chain.
{
  const t = JSON.parse('{"a":{"b":[1,2]}}') as { a?: { b?: number[] }; c?: { d: number } }; console.log(t.a?.b?.[1], t.c?.d ?? "none");
}

// Any to array.
{
  const a: any = { l: [1, 2] }; const l: number[] = a.l; console.log(l.map((x) => x + 1)); const s: string[] = a.z ?? []; console.log(s.length);
}

// Reviver.
{
  const v = JSON.parse('{"a":{"d":"2020-01-01"},"n":[1,2,3],"x":null}', (k, v) => k === "d" ? new Date(v) : k === "x" ? undefined : typeof v === "number" ? v * 2 : v); console.log(v.a.d.getTime(), v.n, "x" in v, v);
}

// Union of three.
{
  type E = { t: "a"; x: number } | { t: "b"; y: string } | { t: "c" }; const es = JSON.parse('[{"t":"c"},{"t":"b","y":"q","zz":1},{"t":"a","x":1}]') as E[]; for (const e of es) { switch (e.t) { case "a": console.log(e.x + 1); break; case "b": console.log(e.y, e); break; case "c": console.log("c", e); } }
}

// Syntax errors.
{
  for (const t of ["", "{", "[1,]", "01", "{a:1}", "1 2", "nul"]) { try { JSON.parse(t); console.log("ok", t); } catch (e) { console.log((e as Error).name); } try { const x: { a: number } = JSON.parse(t); console.log("ok", x); } catch (e) { console.log((e as Error).name); } }
}

// Union with string.
{
  const a = JSON.parse('{"a":"x"}') as { a: string | { b: number } | string[] }; console.log(a.a, typeof a.a); const b = JSON.parse('{"a":{"b":1,"c":2}}') as { a: string | { b: number } }; console.log(typeof b.a === "object" ? b.a.b : 0, b);
}

// Dates.
{
  console.log(new Date(0), new Date(NaN), [new Date(1735689599999)], { d: new Date(-1) }, new Date(951782400000), new Date(253402300800000), new Date(-62198755200000));
}

// Filter any.
{
  const xs: any[] = [{ a: 1 }, { a: 0 }, {}, { a: "x" }]; console.log(xs.filter((x) => x.a), xs.some((x) => x.a), xs.findIndex((x) => x.b)); const g: (x: any) => boolean = (x) => x.a; console.log(g(xs[0]) ? "y" : "n");
}
