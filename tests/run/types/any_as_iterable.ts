function el(x: any): any[] { const out: any[] = []; if (typeof x === "object" && x !== null && Symbol.iterator in x) { for (const v of x as Iterable<any>) out.push(v); } return out; }
console.log(el(new Set([1])), el(new Map([["a", 1]])));
function* g(): Generator<string> { yield "a"; }
console.log(el(g()), el({}));
class C { *[Symbol.iterator](): Generator<number> { yield 3; } }
console.log(el(new C()));
