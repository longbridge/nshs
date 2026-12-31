// Object types with an index signature of the type itself.
interface Tree { [k: string]: Tree }
const x: Tree = { a: { b: {} } };
console.log(x, x.a.b, Object.keys(x.a));
x.z = { q: x.a };
console.log("z" in x, x.z.q.b, JSON.stringify(x));
delete x.z;
console.log(x);
function depth(t: Tree): number {
  let m = 0;
  for (const [, v] of Object.entries(t)) m = Math.max(m, depth(v));
  return m + 1;
}
console.log(depth(x), depth(JSON.parse('{"a":{"b":{"c":{}}}}')));

interface Texts { [k: string]: Texts | string }
const t: Texts = { a: "s", o: { p: "r" } };
for (const k in t) {
  const y = t[k];
  if (typeof y !== "string") console.log(k, y.p);
  else console.log(k, y);
}
interface Lists { [k: string]: number | Lists[] }
const d: Lists = { a: 1, c: [{ b: 2 }] };
const c = d["c"];
if (Array.isArray(c)) console.log(c[0].b, c.length, d);
interface Handlers { [k: string]: (r: Handlers) => void }
const r: Handlers = { a: (r) => console.log(Object.keys(r)) };
r.a(r);

// Type aliases, generic ones too, and one such type as another.
type Same = { [k: string]: Same };
const u: Same = { k: { l: {} } };
const tree: Tree = u;
console.log(u.k.l, Object.values(u), tree);
type Nested<V> = { [k: string]: V | Nested<V> };
const g: Nested<number> = { a: 1, b: { c: 2 } };
console.log(g, { ...g, z: 3 });
interface Opt { [k: string]: Opt | undefined }
const o: Opt = {};
console.log(o.x?.y, o);
