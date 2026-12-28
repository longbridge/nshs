// Evolving arrays, filter(Boolean) and new Array(n) of the expected element
// type.
const xs = [];
xs.push(1);
xs.push(2);
console.log(xs, xs.length, xs[0] + 1);
const ys = [];
for (let i = 0; i < 3; i++) ys.push({ i });
console.log(ys.map((y) => y.i));
let zs = [];
zs.push("a");
zs.push(1);
console.log(zs);
const names: (string | null | undefined)[] = ["a", null, "b", undefined, ""];
console.log(names.filter(Boolean));
const ns = [0, 1, 2].filter(Boolean);
console.log(
  ns,
  [1, 0].map(String),
  ["1", "2"].map(Number),
  ["", "x"].some(Boolean),
  [1, 2].every(Boolean),
);
const objs = [{ a: 1 }, null].filter(Boolean);
console.log(objs.length);
const strs = names.filter(Boolean) as string[];
console.log(strs.join());
const a: number[] = new Array(3);
a.fill(7);
console.log(a);
const b: string[][] = new Array(2);
b[0] = ["x"];
b[1] = [];
console.log(b);
function mk(n: number): boolean[] {
  return new Array(n);
}
console.log(mk(2).fill(true));
class G {
  cells: number[] = new Array(2);
}
const gg = new G();
gg.cells[0] = 1;
gg.cells[1] = 2;
console.log(gg.cells);
const un = new Array(2).fill("z");
console.log(un.join("-"));
function collect(n: number) {
  const out = [];
  for (let i = 0; i < n; i++) {
    if (i % 2) out.push(i);
    else out.push("e" + i);
  }
  return out;
}
console.log(collect(4));
const q = [];
q[0] = 5;
q[1] = 6;
console.log(q);
const late = [];
if (names.length > 2) late.push({ k: "v", n: 1 });
console.log(late.length, late[0].k);
const un2 = [];
un2.unshift(3);
console.log(un2);
