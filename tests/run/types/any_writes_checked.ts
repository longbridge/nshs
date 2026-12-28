// Writes and deletes through any are checked against the types values keep
// in ts-lite.
const o: any = { a: 1, b: "s", c: null };
class K {
  v = 1;
  w?: string = "w";
}
const k: any = new K();
for (const [v, name] of [
  [o, "a"],
  [k, "w"],
  [k, "v"],
] as [any, string][]) {
  try {
    delete v[name];
    console.log(name, name in v, Object.keys(v));
  } catch (e) {
    console.log((e as Error).name, name);
  }
}
const n: any = 5;
function call(f: () => void) {
  return typeof f;
}
try {
  console.log(call(n));
} catch (e) {
  console.log(String(e));
}
const xs: number[] = [1, 2];
const a: any = xs;
try {
  a.push("s");
  console.log(xs);
} catch (e) {
  console.log(String(e));
}
try {
  a[0] = "s";
  console.log(xs);
} catch (e) {
  console.log(String(e));
}
try {
  delete a.nothing;
  o.a = 5;
  o.b = 6;
  console.log(o);
} catch (e) {
  console.log(String(e));
}
export {};
