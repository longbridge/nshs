// Properties read and written by a key of a literal type (`K extends keyof T`).
interface P { x: number[]; y: string }
function get<T, K extends keyof T>(o: T, k: K): T[K] { return o[k]; }
const p: P = { x: [1], y: "s" };
console.log(get(p, "x").length);
function get2<T extends object, K extends keyof T>(o: T, k: K): T[K] { return o[k]; }
console.log(get2(p, "y").length);
class C { n = 1; s = "q"; }
console.log(get(new C(), "s"));
const t = { a: 1, b: "two" };
console.log(get(t, "a"));
function set<T, K extends keyof T>(o: T, k: K, v: T[K]): void { o[k] = v; }
set(p, "y", "changed"); console.log(p.y);
