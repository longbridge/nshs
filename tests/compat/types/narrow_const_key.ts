// nsh-core/nshs#52
const totals: { life?: number; shield?: number } = { life: 4 };
const show = (n: number): string => n.toFixed(1);
for (const key of ["life", "shield"] as const) {
  if (totals[key] !== undefined) console.log(key, show(totals[key]));
}

{
  // A parameter as the key, other tests, and after an assignment.
type K = "life" | "shield";
const t: { life?: number; shield?: number; name: string } = { life: 4, name: "n" };
const show = (n: number): string => n.toFixed(1);
function f(key: K): string { const v = t[key]; if (!t[key]) return "none" + v; return show(t[key]); }
console.log(f("life"), f("shield"));
function g(key: K, o: { [P in K]?: number | string }): string {
  if (typeof o[key] === "string") return o[key].toUpperCase();
  return "no";
}
console.log(g("life", { life: "abc" }), g("shield", { shield: 3 }));
class S { m: { a?: string; b?: string } = { a: "x" }; r(k: "a" | "b"): number { return this.m[k] !== undefined ? this.m[k].length : -1; } }
console.log(new S().r("a"), new S().r("b"));
type AB = "a" | "b";
const lists: { a?: string[]; b?: string[]; c: number } = { c: 1 };
const u: { a?: string; b?: number } = {};
function add(k: AB, v: string): number {
  if (!lists[k]) lists[k] = [];
  lists[k].push(v);
  return lists[k].length;
}
function once(k: AB): string[] {
  if (lists[k] !== undefined) { lists[k] = undefined; }
  return lists[k] ?? ["none"];
}
function two(k: AB): string {
  if (u[k] === undefined) return "-";
  const before = u[k];
  delete u[k];
  return String(before) + (u[k] ?? "gone");
}
console.log(add("a", "x"), add("a", "y"), add("b", "z"), once("a"), once("b"));
u.a = "q"; u.b = 2;
console.log(two("a"), two("b"), two("b"));
const n: { a?: number; b?: number } = { a: 1 };
function inc(k: AB): number { if (n[k] === undefined) n[k] = 0; n[k]++; n[k] += 2; return n[k]; }
console.log(inc("a"), inc("b"), n);
}
export {};

// (Each value is checked once, however many assignments it goes through.)
{
  const u: { a?: number; b?: number } = {};
  const through = (k: "a" | "b") => {
    u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = u[k] = 1;
    return (u[k] ?? 0) + 1;
  };
  console.log(through("b"), u.a, u.b);
}
