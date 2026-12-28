// A property optional in one part of an intersection and required in
// another.
type A = { n?: number; s: string | null; k: "a" | "b" | undefined };
type B = { n: number; s: string; k: "b" | "c" };
const x: A & B = { n: 1, s: "q", k: "b" };
console.log(x.n + 1, x.s.length, x.k);
type C = { v: number | null } & { v: number | undefined };
const c: C = { v: 3 };
console.log(c.v + 1);
