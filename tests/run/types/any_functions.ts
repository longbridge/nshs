// any for a union with function types, an array of them, and calls through
// any with arguments missing.
const o: any = {
  f: (x: any) => typeof x,
  g(x?: number, y?: string) {
    return [x, y];
  },
  h: (x: string, y: number) => x + y,
};
console.log(o.f(1), o.f("s"), o.f({}), o.f(), o.g(), o.g(1));
console.log(o.h("a"));
function call(fn: (x: number) => string) {
  return fn(3);
}
const af: any = (x: any) => typeof x;
console.log(call(af));
function takes(cb: (v: string | number) => string) {
  return cb(1) + cb("a");
}
console.log(takes(af));
type El = string | number | (() => El) | El[] | null;
const an: any = () => "e";
const el: El = an;
console.log(typeof el);
const al: any = ["a", () => "f", ["b"]];
const el2: El = al;
console.log(Array.isArray(el2) && el2.length);
type FU = (() => void) | { m(): number };
const fu: FU = an;
console.log(typeof fu);
const props: any = { header: () => "H", child: { t: 1 } };
interface Pr {
  header: () => string;
  child: { t: number } | (() => number);
}
const pr: Pr = props;
console.log(pr.header(), pr.child);
const fnarg: any = { run: (cb: (n: number) => string) => cb(5) };
console.log(fnarg.run((n: number) => "n" + n));
const n2: any = 5;
console.log(
  typeof n2,
  (function (x: number | (() => number)) {
    return typeof x;
  })(n2),
);
type G = number | (() => number);
const gg: G = n2;
console.log(typeof gg);
function miss(a: number, b: boolean, c: string, d?: number) {
  return [a, b, c, d, typeof a, typeof b];
}
const ma: any = miss;
console.log(ma(), ma(1));
const o2 = {
  n: 1,
  get acc() {
    return this.n;
  },
  set acc(v: number) {
    this.n = v;
  },
};
const oa: any = o2;
oa.acc = 5;
oa.n++;
console.log(o2.n);
console.log(Object.keys(oa));
type E1 = string | number | (() => E1) | E1[];
const a1: any = ["a", "b"];
const e1: E1 = a1;
console.log(e1);
const a2: any = ["a", () => "f"];
try {
  const e2: E1 = a2;
  console.log(e2);
} catch (e) {
  console.log(String(e));
}
const a3: any = ["a", ["b"]];
try {
  const e3: E1 = a3;
  console.log(e3);
} catch (e) {
  console.log(String(e));
}
type E5 = string | (() => E5) | E5[];
const a5: any = ["a", () => "f"];
try {
  const e2: E5 = a5;
  console.log(e2);
} catch (e) {
  console.log(String(e));
}
type E6 = string | null | (() => string) | E6[];
const a6: any = ["a", () => "f"];
try {
  const e2: E6 = a6;
  console.log(e2);
} catch (e) {
  console.log(String(e));
}
export {};
