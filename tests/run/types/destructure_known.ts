// What is known of the properties of an object holds for the variables it is
// destructured into.
function f(opts: { a?: number; b?: string }) {
  opts.a ??= 1;
  const { a } = opts;
  return a + 1;
}
console.log(f({}));
function g(x: { p: { q?: string } }) {
  if (!x.p.q) x.p.q = "d";
  const {
    p: { q },
  } = x;
  return q.length;
}
console.log(g({ p: {} }));
function h(x: { k: "a" | "b" }) {
  if (x.k === "a") {
    const { k } = x;
    const z: "a" = k;
    return z;
  }
  return "no";
}
console.log(h({ k: "a" }));
class C {
  v: string | null = null;
  r() {
    if (this.v === null) return "none";
    const { v } = this;
    return v.toUpperCase();
  }
}
const c = new C();
console.log(c.r());
c.v = "x";
console.log(c.r());
function i(o: { n: number | string; m: { z?: number } }) {
  let n = 0;
  if (typeof o.n === "number" && o.m.z !== undefined) {
    ({ n } = o);
    const { m } = o;
    return n + m.z!;
  }
  return n;
}
console.log(i({ n: 4, m: { z: 2 } }), i({ n: "s", m: {} }));
function j(o: { a?: number; b?: number }) {
  if (o.a === undefined || !o.b) return 0;
  const { a, ...rest } = o;
  const go = () => a * 2;
  o.a = 7;
  return go() + (rest.b ?? 0);
}
console.log(j({ a: 1, b: 2 }), j({}));
// But not for a copy of the object, whose properties may be written.
const opts: { size?: number; done?: () => void } = {};
opts.size = 1;
opts.done = () => {};
const copy = { ...opts, more: 1 };
copy.size = undefined;
copy.done = undefined;
console.log(copy, Object.keys(opts));
