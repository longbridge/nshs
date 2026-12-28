// Type arguments from literals of tuples (new Map([["a", 1]])).
const m0 = new Map([["a", 1]]);
const n0: number | undefined = m0.get("a");
console.log(n0);
const m1 = new Map([
  ["a", 1],
  ["b", 2],
]);
console.log(m1.get("b")! + 1);
const m2: ReadonlyMap<string, number> = new Map([["a", 1]]);
console.log(m2.get("a"));
const m3: Map<string, number | null> = new Map([["a", 1]]);
console.log(m3.get("a"));
function f(m: ReadonlyMap<string, number>) {
  return m.size;
}
console.log(f(new Map([["a", 1]])));
const m4 = new Map([["a", { x: 1 }]]);
console.log(m4.get("a")!.x);
const s1: ReadonlySet<number | string> = new Set([1]);
console.log(s1.has(1));
const s2: Set<number | string> = new Set([1]);
console.log(s2.has(1));
export {};
