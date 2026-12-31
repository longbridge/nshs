// Overloads tried with functions that give `any` values: the first that
// takes them as `any`, as `fn: () => T` does and `fn: () => Promise<T>` does
// not.
interface Resource<T> { (): T | undefined; loading(): boolean; }
function make(fn: () => any): any {
  const v: unknown = fn();
  if (v instanceof Promise) {
    let value: any = undefined;
    let loading = true;
    v.then((x) => { value = x; loading = false; });
    const read = () => value;
    return Object.assign(read, { loading: () => loading });
  }
  return () => fn();
}
export function pf<T>(fn: () => Promise<T>): Resource<T>;
export function pf<T>(fn: () => T): () => T;
export function pf(fn: () => any): any { return make(fn); }
export function vf<T>(fn: () => T): () => T;
export function vf<T>(fn: () => Promise<T>): Resource<T>;
export function vf(fn: () => any): any { return make(fn); }
export function gf<T>(fn: () => Promise<T>): Resource<T>;
export function gf<T>(fn: () => T): () => T;
export function gf<R>(fn: () => R): any { const v = fn(); if (v instanceof Promise) return make(fn); return () => fn(); }

const s = (): any => ({ a: 1, b: { c: [1, 2, "x"] } });
const str = () => '{"a":5}';
const c1 = pf(() => s().a); console.log(c1());
const c2 = vf(() => s().a); console.log(c2());
const c3 = gf(() => s().a); console.log(c3() + 1);
const j1 = pf(() => JSON.parse(str())); console.log(j1().a);
const j2 = vf(() => JSON.parse(str())); console.log(j2().a);
const j3 = gf(() => JSON.parse(str())); console.log(j3().a);
const k1 = pf(() => { const v = s(); if (v.a > 1) return 1; return v.b; }); console.log(k1().c[2]);
const k2 = gf(() => (s().a > 0 ? s().b.c : 0)); console.log(k2()[0]);
const k3 = gf(() => s().zz ?? 0); console.log(k3());
const k4 = gf(() => s().zz || s().b); console.log(k4().c.length);
const k5 = gf(() => s().zz && s().b); console.log(k5());
const k6 = gf(function () { return s().b; }); console.log(k6().c);
const n1 = pf(() => 1); console.log(n1() + 1);
const n2 = gf(() => ({ q: 1 })); console.log(n2().q);
const p1 = pf(async () => s().a); console.log(p1.loading(), p1());
const p2 = pf(async () => 7); console.log(p2.loading(), p2());
const p3 = gf(() => Promise.resolve(s())); console.log(p3.loading());
const p4 = gf(() => Promise.resolve(3)); console.log(p4.loading());
setTimeout(() => console.log(p1.loading(), p1(), p2(), p3()!.a, p4()), 0);
const a = () => 3;
const b: any = gf(() => (a() > 1 ? (a() > 5 ? b() : 9) : 0)); console.log(b());
const b2: any = pf(() => (a() > 5 ? b2() : 0)); console.log(b2());
const named = (): any => s().b; console.log(gf(named)().c.length, pf(named)().c.length);
const an: any = named; console.log(typeof vf(an));
