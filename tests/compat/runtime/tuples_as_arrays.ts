// Tuples are arrays: used as arrays, as tuples of wider types, by index and
// name, and changed by the methods of arrays.
{
  const t: [string, number] = ["a", 1]; const f = (xs: (string | number)[]) => xs.length; console.log(f(t));
  const r: [number, number] = [3, 4]; const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0); console.log(sum(r), Math.max(...r));
  const arr: (string | number)[] = t; console.log(arr); arr.push("z"); console.log(t.length, t, t[1] + 1); t[1] = 5; t[1]++; t[1] += 2; console.log(arr, t[1]);
  const u: [string, unknown] = t; console.log(u, u === (t as unknown), u[1]);
  const rows: [string, number][] = [["x", 1], ["y", 2]]; const show = (rows: [string, unknown][]) => rows.map(([k, v]) => `${k}=${v}`).join("&"); console.log(show(rows), show(Object.entries({ q: 1, w: 2 })));
  const [a, b] = t; const [, c = 3] = t; console.log(a, b, c, [...t], JSON.stringify(t), Array.isArray(t), t.length, 1 in t);
  const m: Map<string, unknown> = new Map<string, number>([["a", 1]]); const o: unknown[] = []; for (const [k, v] of m ?? []) o.push(k, v); console.log(o, [...m.entries()], [...m]);
  const p: [string, number] = JSON.parse('["q",7]'); console.log(p[1] * 2, p); let s = 0; for (const [, n] of rows) s += n; console.log(s);
  type P = [name: string, age: number, ok: boolean]; const ps: P[] = [["b", 2, true], ["a", 1, false]]; ps.sort((x, y) => x[1] - y[1]); console.log(ps, ps.map(([n, g, k]) => k ? n : g)); const an: any = ps[0]; console.log(an[1], an.length); const [n0, ...rest] = ps[0]; console.log(n0, rest);
  const q: [number, number] = [1, 2]; const w: number[] = q; w.push(3); console.log(q.length, [...q], `${q}`, String(q), q + ""); const z: [string, string|undefined] = ["a", undefined]; console.log(`${z}|`); for (const x of q) console.log(x); let n = 0; for (let i = 0; i < q.length; i++) n += q[i]!; console.log(n);
}
{
  const f = (x: { 1: string }) => x[1]; const p: [string, string] = ["q", "z"]; console.log(f(p)); const w = (x: { 1: string }) => { x[1] = "new"; }; w(p); console.log(p);
  const p2: [string, number] = ["a", 2]; const g = (x: { 1: number }) => x[1]; console.log(g(p2)); const mt: { 0: string; 1: number } = p2; console.log(mt[0], mt[1], mt); mt[1] = 9; console.log(p2, mt[1]);
}
{
  const t: [string, number] = ["a", 1]; t.push("x"); console.log(t, t.length, t[1] + 1); console.log(t.pop(), t.pop(), t.length, t);
  const n: [number, number, number] = [3, 1, 2]; n.sort((a, b) => a - b); n.reverse(); console.log(n, n[0]); n.shift(); n.unshift(9); console.log(n); n.splice(0, 1); n.fill(0); console.log(n);
  const r: [number, number] = [10, 2]; if (r[0] > r[1]) r.reverse(); console.log(r); type R = [from: number, to: number]; const norm = (x: R): R => x.sort((a, b) => a - b) as R; console.log(norm([5, 4]));
  const q: [string, number?] = ["k", 1]; q.pop(); console.log(q, q[1]);
}
