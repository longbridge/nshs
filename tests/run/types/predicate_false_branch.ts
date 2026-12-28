function g(x: number[] | Set<number>): x is number[] | Set<number> { return true; }
function k(x: number[] | Set<number>): number { if (g(x)) return 1; const n: never = x; return n; }
console.log(k([1]));
function g2<S>(x: S): x is Extract<S, Iterable<unknown>> { return true; }
function k2(x: number[] | Set<number>): number { if (g2(x)) return 1; const n: never = x; return n; }
console.log(k2([1]));
