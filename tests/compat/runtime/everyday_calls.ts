// Overloads, predicates and dynamic values with the built-in functions

// Filter unknown by predicate.
{
  const isStr = (x: unknown): x is string => typeof x === "string"; const xs: unknown[] = [1, "a", null, "b"]; console.log(xs.filter(isStr).map((s) => s.toUpperCase())); console.log(xs.filter((x): x is string => typeof x === "string").map((s) => s.length)); const ys = xs.filter((x): x is number => typeof x === "number"); console.log(ys[0].toFixed(1));
}

// Filter unknown inferred predicate.
{
  const xs: unknown[] = [1, "a"]; console.log(xs.filter((x) => typeof x === "string").map((s) => s.toUpperCase()));
}

// Filter unknown objects.
{
  const xs: unknown[] = [{ n: 1 }]; console.log(xs.filter((x): x is { n: number } => typeof x === "object").map((x) => x.n));
}

// Filter generic predicate.
{
  const nn = <T,>(x: T | null | undefined): x is T => x != null; console.log([1, null, 2, undefined].filter(nn).map((x) => x + 1)); function notNil<T>(x: T | null): x is T { return x !== null; } console.log(["a", null].filter(notNil).map((x) => x.length));
}

// From entries number keys.
{
  const m = Object.fromEntries([1, 2].map((x) => [x, x * 2])); console.log(m[1], m); const r: Record<number, string> = Object.fromEntries([1, 2].map((x) => [x, "v" + x] as const)); console.log(r[1], r); const xs = [{ id: 1, n: "a" }, { id: 2, n: "b" }]; const o = Object.fromEntries(xs.map((x) => [x.id, x])); console.log(o[2].n, o);
}

// From entries strings.
{
  const s = "k1=v1&k2=v2"; console.log(Object.fromEntries(s.split("&").map((p) => p.split("=")))); const xs = [[1, "a"], [2, "b"]]; console.log(Object.fromEntries(xs.map(([n, s]) => [s, n])));
}

// Assign many.
{
  const o = Object.assign({}, { a: 1 }, { b: 2 }, { c: 3 }, { d: 4 }, { e: 5 }); console.log(o); const src = [{ a: 1 }, { a: 2 }]; console.log(Object.assign({}, ...src)); const t: any = {}; Object.assign(t, { a: 1 }); Object.assign(t, null, undefined); console.log(t, Object.assign({ a: 1 }, { b: 2 }, null, { a: 3 }));
}

// Assign arrays.
{
  console.log(Object.assign([1, 2], [3]));
}

// Reduce any.
{
  const pipe = (...fs: Function[]) => (x: any) => fs.reduce((a, f) => f(a), x); console.log(pipe((x: number) => x + 1, (x: number) => x * 2)(5)); const fs: ((x: any) => any)[] = [(n: number) => n + 1, String, (s: string) => s + "!"]; console.log(fs.reduce((a, f) => f(a), 1 as any));
}

// Reduce empty object.
{
  const r = ["a", "b"].reduce((a, x, i) => ({ ...a, [x]: i }), {}); console.log(r); const g = ["x", "yy"].reduce<Record<string, number>>((a, x) => ({ ...a, [x]: x.length }), {}); console.log(g);
}

// Flat map mixed.
{
  console.log([1, 2, 3].flatMap((x) => (x % 2 ? x : [x, 0])), [1, 2, 3].flatMap((x) => (x === 2 ? [] : x)), [1, 2].flatMap((x) => [x, [x]]));
}

// Flat deep.
{
  console.log([1, [2, [3, [4]]]].flat(2), [[["a"]]].flat(2), [1, [2, [3, [4]]]].flat(Infinity));
}

// Reduce mixed return.
{
  const f = (o: any) => { switch (o.t) { case 1: return "one"; case "x": return "ex"; default: return o.t ?? "nil"; } }; console.log(f({ t: 1 }), f({ t: "x" }), f({}), f({ t: true }));
}

// Replace callback any.
{
  const v: Record<string, any> = { name: "Bo", n: 3 }; console.log("Hi {name}, {n} {x}".replace(/\{(\w+)\}/g, (m, k) => v[k] ?? m));
}

// Union of arrays.
{
  const x = [1, 2] as number[] | string[]; console.log(x.length, x[0], x.map((y) => typeof y), x.slice(1), x.some((y) => !y)); x.forEach((y) => console.log(y)); const xs = [[1], ["a"]]; console.log(xs.map((x) => x.length)); const z = [1].length > 2 ? [1] : ["a"]; console.log(z.length, z.join(), z[0]); for (const v of x) console.log(v); console.log([...x, true]);
}

// String or strings.
{
  const f = (x: string | string[]) => [x.length, x.includes("a"), x.indexOf("b"), x.slice(1), x[0], x.concat("z")]; console.log(f(["a", "b"]), f("ab"));
}
