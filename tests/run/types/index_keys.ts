// Object types whose keys are numbers are no tuples; keys that are array
// indices come first.
const a = { "0": "x" };
console.log(JSON.stringify(a), Array.isArray(a), a, a[0], a["0"]);
const n = { r: { "0": "x", "1": "y" }, s: { 0: "zero", 1: "one" } };
console.log(JSON.stringify(n), n);
const u: unknown = n;
const w: any = n;
console.log(JSON.stringify(u), JSON.stringify(w), Array.isArray(w.r), w.s[1], w.r["0"]);
type Table = { 0: string; 1: string };
const t: Table = { 0: "a", 1: "b" };
const pair: [string, string] = ["a", "b"];
console.log(JSON.stringify(t), JSON.stringify(pair), t, pair);
let either: Table | [string, string] = pair;
console.log(Array.isArray(either));
either = t;
console.log(Array.isArray(either));
const mix: [string, number] = ["m", 2];
const mt: { 0: string; 1: number } = mix;
console.log(mt[0], mt[1], JSON.stringify(mt));
function names(d: 0 | 1): string {
  return n.s[d];
}
console.log(names(0), names(1));
const o = { "1": "x", "0": "y", z: 1 };
console.log(JSON.stringify(o), Object.keys(o), Object.values(o), Object.entries(o), o);
for (const k in o) console.log(k);
const sp = { b: 1, ...o, "10": 3, "2": 4, "-1": 5, "01": 6 };
console.log(JSON.stringify(sp), Object.keys(sp), sp);
interface I {
  z: number;
  1: string;
  0: string;
}
const i: I = o;
console.log(JSON.stringify(i), Object.keys(i));
for (const k in i) console.log(k);
const anyO: any = { q: 1, 5: 2, 3: 1 };
anyO[4] = 9;
console.log(JSON.stringify(anyO), Object.keys(anyO));
const m = {
  1() {
    return "one";
  },
  get 0() {
    return "zero";
  },
};
console.log(m[1](), m[0], Object.keys(m));
type P = Partial<Table>;
const p: P = { 1: "b" };
console.log(JSON.stringify(p), Array.isArray(p));
type R = Record<0 | 1, number>;
const r: R = { 1: 1, 0: 0 };
console.log(JSON.stringify(r), r);
const list = [
  { 0: 1, 1: 2 },
  { 0: 3, 1: 4 },
];
console.log(
  JSON.stringify(list),
  list.map((x) => x[1]),
);
const parsed = JSON.parse('{"0":"p","1":"q"}') as Table;
console.log(parsed[0], parsed[1], JSON.stringify(parsed));
type MPa<T> = { [K in keyof T]: boolean };
type MP = MPa<[string, number]>;
const mp: MP = [true, false];
console.log(JSON.stringify(mp), mp.length);
const { 0: first, 1: second } = t;
console.log(first, second);
