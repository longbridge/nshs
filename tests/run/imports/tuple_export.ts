// Functions of another module whose results are mapped over the tuple type
// of an array literal argument.
import { all, settle, lens, type Wrap } from "./modules/tuple_lib.ts";
const l = lens([1, "a", true]);
console.log(l, l.length, l[2]);
const r = await all([Promise.resolve(1), "x", Promise.resolve(true)]);
console.log(r, r[0] + 1, r[1].length, r[2]);
const [a, b] = await all([Promise.resolve(1), Promise.resolve("s")]);
console.log(a + 1, b.toUpperCase());
const xs: Promise<number>[] = [Promise.resolve(1), Promise.resolve(2)];
const ys = await all(xs);
console.log(ys.reduce((p, q) => p + q, 0));
const s = await settle([Promise.resolve(1), Promise.reject(new Error("no"))]);
console.log(s[0].status, s[1].status, s[1].status === "rejected" && s[1].reason.message);
if (s[0].status === "fulfilled") console.log(s[0].value + 1);
const w: Wrap<[number, string]> = [{ v: 1 }, { v: "q" }];
console.log(w[0].v + 1, w[1].v.length);
const e = lens([]);
console.log(e.length);
