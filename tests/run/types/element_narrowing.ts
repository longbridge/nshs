// Elements of arrays and dictionaries narrowed by a constant or by the
// value of a variable, until one is assigned.
interface V {
  x: number;
  next?: V;
}
const o: Record<string, V | undefined> = { a: { x: 1 } };
function get(k: string): number {
  if (o[k]) return o[k].x;
  return -1;
}
console.log(get("a"), get("b"));
const arr: (V | null)[] = [{ x: 2 }, null];
for (const i of arr.keys()) {
  const at = i;
  if (arr[at] !== null) console.log(arr[at].x);
  else console.log("null");
}
if (arr[0]) console.log(arr[0].x);
const key = "a";
if (o[key] !== undefined) console.log(o[key].x + 1);
type S = { kind: "a"; n: number } | { kind: "b"; s: string };
const ss: S[] = [
  { kind: "a", n: 1 },
  { kind: "b", s: "q" },
];
for (const i of [0, 1]) {
  if (ss[i].kind === "a") console.log(ss[i].n);
  else console.log(ss[i].s);
}
const us: unknown[] = [1, "s"];
if (typeof us[0] === "number") console.log(us[0] + 1);
const m: { [id: string]: number | string } = { p: 1, q: "z" };
for (const k in m) {
  if (typeof m[k] === "string") console.log(m[k].toUpperCase());
  else console.log(m[k] + 1);
}
const nested = { list: [null, { x: 5 }] as (V | null)[] };
const j = 1;
if (nested.list[j]) console.log(nested.list[j].x);
// Forgotten when the element, or the variable, is assigned.
function first(vs: (V | null)[], at: number): string {
  if (vs[at] === null) return "none";
  const was = vs[at].x;
  vs[0] = null;
  return was + " " + (vs[at] === null);
}
console.log(first([{ x: 7 }], 0), first([null, { x: 8 }], 1));
let g = 0;
const seen: string[] = [];
const words: (string | string[])[] = ["one", ["t", "wo"], "three"];
while (g < words.length) {
  const w = words[g];
  seen.push(typeof w === "string" ? w : w.join("-"));
  g++;
}
console.log(seen);
