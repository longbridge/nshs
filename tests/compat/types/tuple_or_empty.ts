// nsh-core/nshs#55
const sets: Record<string, [number[], number[]]> = { a: [[1], [2, 3]] };
for (const id of ["a", "b"]) {
  console.log((sets[id] ?? []).map((x) => x.length).join());
  console.log((sets[id] ?? []).flat().length);
  for (const [n, x] of (sets[id] ?? []).entries()) console.log(n, x.length);
}
export {};

const mixed: Record<string, [string, number]> = { a: ["x", 1] };
const [name, n] = mixed["a"] ?? [];
const [no, none] = mixed["b"] ?? [];
console.log(name, n, no, none);
console.log((mixed["a"] ?? []).length, (mixed["b"] ?? []).length);
console.log((mixed["a"] || []).map((x) => typeof x).join());
const same = mixed["a"] ?? ["y", 2];
console.log(same[1].toFixed(1));

const show = (x: unknown) => String(x);
const pairs: Record<string, [number, number]> = { a: [1, 2] };
for (const id of ["a", "b"]) {
  const v = mixed[id] ?? [];
  let i = 0;
  i = 1;
  console.log(show(v[0]), show(v[1]), show(v[i]));
  const w = mixed[id] || [];
  console.log(w.length, w.map((x) => typeof x).join(), w.includes("x"));
  const p = pairs[id] ?? [];
  console.log(show(p[0]), p[1] === undefined, [...p].length);
  const [head, ...rest] = pairs[id] ?? [];
  console.log(head, rest.length);
}
const exact: [number, number] | [] = pairs["b"] ?? [];
console.log(exact.length);
const list: (number | string)[] = mixed["b"] ?? [];
list.push(3, "k");
console.log(list.join());
