// What the iterators of arrays, strings and collections say they are.
const m = new Map([[1, 2]]), s = new Set([1]);
const its: any[] = [[1].values(), [1].keys(), [1].entries(), [][Symbol.iterator](), m.keys(), m.values(), m.entries(), m[Symbol.iterator](), s.values(), s.entries(), s[Symbol.iterator](), "ab"[Symbol.iterator](), "ab".matchAll(/a/g), new Uint8Array(1).values(), (function* () { yield 1; })()];
for (const i of its) console.log(Object.prototype.toString.call(i), String(i), i[Symbol.toStringTag]);
async function* ag() { yield 1; } console.log(Object.prototype.toString.call(ag()));
console.log([1].values(), (function* () { yield 1; })(), { it: [1].keys() });
console.log(String.raw({ raw: ["a", "b"] }, 1), String.raw({ raw: ["p", "q", "r"] }, 1, 2, 3));
