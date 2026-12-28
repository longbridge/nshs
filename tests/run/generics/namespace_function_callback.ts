const xs = [1, 2, Infinity];
console.log(xs.every(Number.isFinite), xs.filter(Number.isFinite).length, xs.map(Number.isInteger).join());
function id<T>(x: T): boolean { return typeof x === "number"; }
console.log([1].every(id), [1].map(id).join()); function ga<U, R>(xs: U[], f: (x: U, i: number) => R): R { return f(xs[0], 0); } console.log(ga([1], Number.isFinite), ga([1], id));
