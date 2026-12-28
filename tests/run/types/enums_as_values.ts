export {};
{
enum E { A, B = 5, C } enum S { X = "x", Y = "yy" } const enum K { P = 1 }
console.log(Object.keys(E), Object.values(S), Object.entries(S));
}
{
enum S { X = "x", Y = "yy" } type Key = keyof typeof S; const k: Key = "X"; console.log(S[k]); for (const v of Object.values(S)) console.log(v); function pick(k: keyof typeof S): S { return S[k]; } console.log(pick("Y"));
}
{
enum E { A, B = 5 } const e = E; console.log(e.A, e, E[5]); function f<T extends object>(o: T): string[] { return Object.keys(o); } console.log(f(E)); const m: Record<string, string | number> = E; console.log(m["A"]); console.log("A" in E, typeof E); const all = { E }; console.log(all.E.B); for (const n in E) console.log(n); type T = typeof E; const t: T = E; console.log(t.B);
}
