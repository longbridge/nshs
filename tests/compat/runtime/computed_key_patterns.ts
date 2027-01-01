// Computed keys in object patterns, wherever a pattern may be.
type D = Record<string, number>;
const k1 = "a", o = { a: 1, b: "x", c: true };
const d: D = { p: 1, q: 2, r: 3 };
let id = "p";
// parameters
const f = ({ [id]: v, ...rest }: D) => [v, Object.keys(rest).join()];
console.log(f(d), f({ z: 1 }));
function g({ [k1]: v, ...rest }: typeof o) { return [v, JSON.stringify(rest)].join(); }
console.log(g(o));
const upd = (fn: (x: D) => D) => fn(d);
console.log(upd(({ [id]: _, ...rest }) => rest));
// defaults, nested
const h = ({ [id + "!"]: v = 9, q }: D) => v + q;
console.log(h(d));
const n = ({ in: { [id]: v, ...rest } }: { in: D }) => [v, rest];
console.log(n({ in: d }));
// for of, assignment, catch
for (const { [id]: v, ...rest } of [d, { p: 5, s: 6 } as D]) console.log(v, rest);
let v2 = 0, r2: D = {};
({ [id]: v2, ...r2 } = d);
console.log(v2, r2);
let order: string[] = [];
const key = (s: string) => { order.push(s); return s; };
const m = ({ [key("p")]: a, [key("q")]: b }: D) => a + b;
console.log(m(d), order);
const any: any = { p: 1, q: [2] };
const z = ({ [id]: a, ...rest }: any) => [a, rest];
console.log(z(any));
// a number as the key
const num = ({ [1]: a, [id.length]: b, ...rest }: Record<number, string>) => [a, b, rest];
console.log(num({ 1: "x", 2: "y" }));
const { [id]: top, ...others }: D = d;
console.log(top, others);
export {};
