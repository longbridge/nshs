// Narrowing kept in functions made after the last assignment

// Let narrowed in closure.
{
  function f(m: Map<string, Set<number>>) { let s = m.get("a"); if (!s) { s = new Set(); m.set("a", s); } s.add(1); return () => s.delete(1); } console.log(f(new Map())());
}

// Parameter narrowed in closure.
{
  function g(n?: number, t: string | null = null) { if (n === undefined) n = 4; t = t ?? "z"; return [1].map((x) => x + n + t.length); } console.log(g(), g(1, "ab"));
}

// Module let narrowed in closure.
{
  let s: string | null = [1].length > 0 ? "a" : null; if (s === null) throw 1; s = s + "b"; const h = () => s.length; console.log(h());
}

// Assigned later in loop.
{
  let v: number | undefined; const fs: (() => number)[] = []; for (let i = 0; i < 2; i++) { if (v === undefined) v = i; fs.push(() => v ?? -1); v = undefined; } console.log(fs.map((f) => f()));
}

// Nested closure.
{
  function k() { let a: { n: number } | null = null; a = { n: 3 }; return () => () => a.n; } console.log(k()()());
}

// Call element of any.
{
  const o: any = { a: [(x: any) => x], on: {} }; console.log(o.a[0](4)); o.on["e"] = [(x: any) => x + 1]; console.log(o.on.e[0](4)); const l: any = [(x: any) => x * 2]; console.log(l[0](4), l.map((f: any) => f(1)));
}

// For in array.
{
  const a = [1, 2, 3]; const out: number[] = []; for (const k in a) out.push(a[k]); console.log(out); const key: any = "1"; console.log(a[key]); for (const k in a) a[k] = a[k] * 2; console.log(a);
}

// For in string.
{
  const t = "abc"; let r = ""; for (const k in t as any) r = t[k as any] + r; console.log(r);
}

// Narrowed object let.
{
  let cfg: { port?: number } | undefined; cfg = { port: 1 }; const p = () => cfg.port; console.log(p());
}
