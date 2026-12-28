// Spreads of any values in object literals.
const a: any = { x: 1, y: { z: 2 } }; const s = { ...a, k: 1 }; console.log(s.x, s.y.z, s.k, s);
const t = { x: 0, ...a, y: [1], f: (n: number) => n + 1, "a-b": 2, ...(null as any) }; console.log(t, t.f(2), Object.keys(t));
interface P { x: number; k?: string } const p: P = { ...a, k: "s" }; console.log(p.x, p.k);
function g(o: any) { return { ...o }; } console.log(g({ q: 1 }).q, g(undefined));
const nested = { inner: { ...a }, n: 1 }; console.log(nested.inner.x + nested.n);
const arr = [1, 2].map((i) => ({ ...a, i })); console.log(arr[1].i, arr[0].x, JSON.stringify(arr));
