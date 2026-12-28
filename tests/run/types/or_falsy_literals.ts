function f(l: readonly number[] | null | undefined | false): number { const xs: readonly number[] = l || []; return xs.length; }
function g(l: number[] | false): number { const xs = l || [9]; return xs.length; }
function h(l: "" | "a"): string { const x: "a" | "z" = l || "z"; return `${x}`; }
function k(l: true | null): boolean { const x: true = l || true; return x; }
function m(a: number[] | true): number[] | true { return a && [1]; }
console.log(f([1]), f(null), f(false), f(undefined), g(false), g([1, 2]), h(""), h("a"), k(null), m([2]), m(true));
