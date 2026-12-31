// `any` for type parameters with constraints, in mapped types, and values that
// cannot be there as arguments.
type DeepPartial<T> = {
  [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K];
};
function merge<T extends object>(a: T, b: DeepPartial<T>): T {
  const o: any = Array.isArray(a) ? [...a] : { ...a };
  for (const k of Object.keys(b) as (keyof T)[]) {
    const v = b[k];
    o[k] = v && typeof v === "object" ? merge(o[k], v as any) : v;
  }
  return o;
}
console.log(merge({ a: 1, b: { c: 2, d: { e: 3 } } }, { b: { d: { e: 9 } } }));
function keys<T extends object>(o: T) {
  return Object.keys(o).length;
}
const x: any = { p: 1, q: 2 };
console.log(keys(x), keys(x as { p: number }));
function copy<T extends { id: number }>(o: T): T {
  return { ...o, id: o.id + 1 };
}
const y: any = { id: 1, z: "z" };
console.log(copy(y), copy(y).z);
function first<T extends unknown[]>(o: T): T[0] {
  return o[0];
}
const z: any = [4, 5];
console.log(first(z));
function str<T extends string | number>(o: T): string {
  return typeof o === "string" ? o.toUpperCase() : o.toFixed(1);
}
const s: any = "a";
const n: any = 2;
console.log(str(s), str(n));
function deepMerge<
  T extends Record<string, any>,
  U extends Record<string, any>,
>(t: T, u: U): T & U {
  const out: Record<string, any> = { ...t };
  for (const [k, v] of Object.entries(u)) {
    if (v && typeof v === "object" && !Array.isArray(v) && k in out)
      out[k] = deepMerge(out[k], v);
    else out[k] = v;
  }
  return out as T & U;
}
console.log(
  deepMerge({ a: { b: 1, c: [1] }, d: 1 }, { a: { c: [2], e: null }, f: "f" }),
);
function clone<T>(v: T): T {
  if (Array.isArray(v)) return v.map((e) => clone(e)) as any;
  if (v && typeof v === "object") {
    const r: any = {};
    for (const k in v) r[k] = clone(v[k]);
    return r;
  }
  return v;
}
const c = clone({ a: [1, { b: 2 }], n: null as null | string });
console.log(c);
