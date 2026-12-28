// What is spread into a literal for a union with a record keeps all its
// properties, also where the union has an object type that lacks them.
class A { l = 1; }
const H = { "User-Agent": "g" };
interface J { z?: string }
interface K { z(): string }
type U1 = Iterable<[string, string]> | Record<string, string>;
type U2 = J | Record<string, string>;
type U3 = A | K | Record<string, string>;
const show = (u: object): void => { console.log(JSON.stringify(u), Object.keys(u).join()); };
const u1: U1 = { ...H, b: "x" }; show(u1);
const u2: U2 = { ...H, b: "x" }; show(u2);
const u3: U3 = { b: "x", ...H }; show(u3);
const u4: U2 = { ...H, z: "z" }; show(u4);
const u5: U2 = { ...H }; show(u5);
interface Init { headers?: A | U1; method?: string }
function f(i?: Init): void { console.log(JSON.stringify(i?.headers)); }
f({ headers: { ...H, Accept: "x" } });
f({ headers: { Accept: "x", ...H } });
f({ method: "POST", headers: { "Content-Type": "t", ...(H["User-Agent"] === "g" ? H : {}) } });
const o: J | object = { ...H, z: "q" }; show(o);
// (Into a record: one of several objects, or none.)
const c = Date.now() > 0;
const d1: Record<string, string> = { q: "t", ...(c ? H : {}) }; show(d1);
const d2: Record<string, string> = { q: "t", ...(c ? H : { b: "2" }), z: "z" }; show(d2);
const d3: Record<string, string> = { q: "t", ...(c ? { b: "2" } : H) }; show(d3);
const d4: Record<string, string> = { q: "t", ...(c ? undefined : H), ...(c && { r: "r" }), ...(!c && H) }; show(d4);
const d5: Record<string, number> = { ...(c ? { a: 1, b: 2 } : { a: 3 }), a: 9 }; show(d5);
const d6 = { ...d5, ...(c ? { x: 1 } : { y: 2 }) }; show(d6);
// (`{}`: what it has is copied at run time.)
interface S { a: string }
const s: S = { a: "g" };
const t1 = { q: 1, ...(c ? s : {}), ...(!c ? s : {}) }; show(t1);
const x1 = c ? s : {}; show({ ...x1 });
const x2 = c ? H : {}; show({ ...x2 });
console.log(x2["User-Agent"], x2 === H);
const f1 = (o: {}): object => ({ q: 1, ...o });
show(f1({ a: 1 })); show(f1([1])); show(f1({}));
