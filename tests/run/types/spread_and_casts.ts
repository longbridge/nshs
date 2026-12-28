export {};
{
const a = Object.fromEntries([["x", "s"]]) as { x: string }; console.log(a.x);
const r: Record<string, string | string[]> = { x: "s", y: ["t"] }; const b = r as { x: string; y: string[] }; console.log(b.x, b.y);
const c = r as unknown as { x: string; y: string[] }; console.log(c.y.length);
const m: Record<string, string | number | boolean> = { a: 1, b: "s", c: true }; const t = m as { a: number; b: string; c: boolean }; console.log(t.a + 1, t.b.length, !t.c, t); const n = Object.fromEntries(Object.entries({ q: 1, z: "k" })) as { q: number; z: string }; console.log(n.q, n.z, { ...n });
}
{
type State = { status: "idle" } | { status: "loading"; since: number } | { status: "error"; error: Error };
const f = (s: State): State => ({ ...s, status: "error", error: new Error("q") }); const r = f({ status: "loading", since: 1 }); console.log(r.status); const g = (s: State): State => { const n: State = { ...s, status: "idle" }; return n; }; console.log(g({ status: "idle" }).status);
type S2 = { k: "a"; v: number } | { k: "b"; w: string }; const h = (s: S2): S2 => ({ ...s }); console.log(h({ k: "b", w: "q" })); const h2 = (s: S2): S2 => s.k === "a" ? { ...s, v: s.v + 1 } : { ...s, w: s.w + "!" }; console.log(h2({ k: "b", w: "q" }), h2({ k: "a", v: 1 }));
}
