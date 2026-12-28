// A generic function as `any`: its type parameters are what their
// constraints allow.
const table = { a: 1, b: "two" };
function read<K extends keyof typeof table>(name: K): (typeof table)[K] { return table[name]; }
function first<T>(xs: T[], other: T): T { return xs.length > 0 ? xs[0] : other; }
const r: any = read;
console.log((read as any)("a"), r("b"), read("a"));
console.log((first as any)([3, 4], 0), (first as any)([], "none"));
