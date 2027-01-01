// Unions of tuples of different lengths: only the length tells them apart.
type M = [string, number] | [boolean, number, string];
function g(m: M) { const b: number = m[1]; const a: string | boolean = m[0]; let s = ""; for (const x of m) s += String(x) + ","; return s + b + a + m.length; }
console.log(g(["q", 2]), g([true, 3, "z"]));
type N = [1] | [1, 2] | []; function h(n: N) { let t = 0; for (const x of n) t += x; return t + n.length * 100; } console.log(h([]), h([1]), h([1, 2]));
type P = ["a", "b"] | ["c", "d"]; function p(x: P) { const k: "a" | "c" = x[0]; return k + x[1] + x.length; } console.log(p(["a", "b"]), p(["c", "d"]));
