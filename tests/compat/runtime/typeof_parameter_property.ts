// The type of a property of a parameter, one of several types too.
export {};
type M = { kind: "p" } | { kind: "q" };
function f(m: M): string {
  const k: typeof m.kind = m.kind;
  return k;
}
console.log(f({ kind: "q" }));
function g(m: { a: { b: number } }, n: typeof m.a): typeof m.a.b { const z: typeof m.a = m.a; return z.b + n.b; }
console.log(g({ a: { b: 1 } }, { b: 2 }));
