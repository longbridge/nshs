// Properties updated by a key that is one of several literals.
const o = { a: 1, b: 2, c: "s" };
type NK = "a" | "b";
function put(k: NK, v: number): void { o[k] = v; }
put("a", 5); put("b", 6); console.log(JSON.stringify(o));
for (const k of ["a", "b"] as const) o[k] += 1;
console.log(JSON.stringify(o));
const f: any = (x: any) => x.length;
console.log(f([]), f({ y: [] }) === undefined);
class C { n = 1; m = 2; }
function bump<K extends keyof C>(c: C, k: K): void { c[k]++; }
const c = new C(); bump(c, "m"); console.log(c.m);
