// `undefined` in the representation of a number or a boolean, in a union
interface A { n: number; b: boolean; s: string; k: "x" | "y"; u?: number; e: 1 | 2 }
const l: A[] = [{ n: 0, b: false, s: "", k: "x", e: 1 }];
for (const i of [0, 5]) {
  const n = l[i] && l[i].n, b = l[i] && l[i].b, k = l[i] && l[i].k, e = l[i] && l[i].e, u = l[i] && l[i].u;
  console.log(n, b, k, e, u, typeof n, typeof b, typeof e);
  console.log(`${b}`, b === false, b === undefined, JSON.stringify({ n, b, e }), [b, n].join());
  const st = new Set([b]); console.log(st.has(false), st.size);
  const mp = [b].map((x) => !x); console.log(mp[0], b ? 1 : 2, b || "or", (b as boolean | undefined) ?? "nn");
  const f = (x: boolean) => (x === true ? "t" : x === false ? "f" : "u"); console.log(f(b), f(l[i] && l[i].n > -1));
  let c = l[i] && l[i].b; c = c || !c; console.log(c);
  console.log((l[i] && l[i].b) === (l[i] && l[i].b), l[i] && l[i].b && l[i].n > 0, l[i] && l[i].s);
  let t = 0; t += l[i] && l[i].n; console.log(t, Math.max(l[i] && l[i].n, 3), (l[i] && l[i].n) > 1);
  switch (l[i] && l[i].b) { case false: console.log("F"); break; case true: console.log("T"); break; default: console.log("D"); }
}
async function q(i: number): Promise<boolean> { return l[i] && l[i].b; }
q(5).then((x) => console.log(x, typeof x));
const any: unknown = l[9] && l[9].b; console.log(any, typeof any);
function* gg(): Generator<number> { yield l[9] && l[9].n; } console.log([...gg()]);
const o = JSON.parse("{}") as { b: boolean; n: number };
const b = o.b, n = o.n;
console.log((b as boolean | undefined) ?? "none", (n as number | undefined) ?? "none");
console.log((b as boolean | string | undefined) === undefined, typeof (n as number | string | undefined));
export {};
