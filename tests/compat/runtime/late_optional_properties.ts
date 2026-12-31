// Optional members of many types, put on objects of a class later.
class P { constructor(public id: number) {} }
interface X { id: number; cb?: (a: string, b?: number) => string; pick?: string | (() => string); list?: string[]; when?: Date; m?: Map<string, number>; kind?: "a" | "b"; make?: new () => P; many?: ((x: number) => number) | ((x: string) => string); gen?(): Generator<number>; p?: Promise<string>; t?: [number, string]; get acc(): number | undefined; }
const p = new P(1);
Object.assign(p, { cb: (a: string, b?: number) => a + (b ?? "-"), pick: () => "fn", list: ["l"], when: new Date(0), m: new Map([["k", 1]]), kind: "b", p: Promise.resolve("pr"), t: [1, "t"], gen: function* () { yield 7; }, acc: 12 });
const show = async (x: X) => {
  console.log(x.id, x.cb?.("q"), x.cb?.("q", 2), typeof x.pick === "function" ? x.pick() : x.pick, x.list, x.when?.getTime(), x.m?.get("k"), x.kind, x.make, x.many, x.t?.[1], x.acc);
  if (x.gen) console.log([...x.gen()]);
  console.log(await x.p);
};
show(p as X).then(() => show(new P(2) as X));
