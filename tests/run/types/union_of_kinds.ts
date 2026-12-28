function f(m: string | Uint8Array): number { return m.length; }
function g(m: string | Uint8Array): boolean { return m[0] !== 5; }
console.log(f("abc"), f(new Uint8Array(4)), g("x"), g(new Uint8Array([5])));
function h(m: string | number[]): number { return m.length; }
console.log(h([1]), h("ab"));
for (const [code, reason] of [[1001], [2999], [1000, "x"]] as [number, string?][]) console.log(code, reason);
for (const v of ["héllo", new Uint8Array([7, 8]), ["a", "b", "c"]] as (string | Uint8Array | string[])[]) console.log(v.length, v[1]);
