// Instances given more properties, as interfaces that declare them.
export {};
class N {
  constructor(public n: number) {}
  dbl() { return this.n * 2; }
  get neg() { return -this.n; }
}
interface E1 { n: number; extra: number }
interface E2 extends N { extra: number; s?: string }
interface E3 { dbl(): number; extra: number | string; k: string[] }
const e1: E1 = Object.assign(new N(1), { extra: 5 });
console.log(e1.n + e1.extra, e1);
e1.extra++;
console.log(e1.extra);
const e2: E2 = Object.assign(new N(2), { extra: 6 });
console.log(e2.dbl(), e2.neg, e2.extra, e2.s, e2 instanceof N);
const back: N = e2;
console.log(back.dbl());
const f = (n: number): E3 => Object.assign(new N(n), { extra: "x", k: ["a"] });
console.log(f(3).dbl(), f(3).extra, f(3).k.length);
interface TE extends TypeError { path: string }
const mk = (p: string): TE => Object.assign(new TypeError("bad"), { path: p });
const g = (t: TE) => t.path + t.message + t.name;
console.log(g(mk("p")), g(Object.assign(new TypeError("w"), { path: "q" })));
const r = Object.assign(new RangeError("r"), { code: 4 });
const c: { code: number; message: string } = r;
console.log(c.code, c.message);
