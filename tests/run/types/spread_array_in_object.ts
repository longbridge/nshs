// Arrays and tuples spread into object literals: their elements by index;
// nothing of undefined and null.
const o = { ...["a", "b"], mode: 1 };
console.log(o, JSON.stringify(o), Object.keys(o));
const t: [string, number] = ["q", 1];
const p = { ...t, z: true };
console.log(p, p[0], p[1]);
const xs: number[] = [5, 6];
const q = { ...xs, mode: 2 };
console.log(q, JSON.stringify(q), Object.keys(q));
const e = { ...([] as string[]), m: 1 };
console.log(e);

const a: any = { ...xs, k: 1 };
console.log(a[0], a.k);
const f = { ...(undefined as { a: number } | undefined), ...null, z: 1 };
console.log(f);
const strs = ["x", "y"];
const both = { first: 0, ...strs, last: 9 };
console.log(both, JSON.stringify(both), (both as any)[1]);
