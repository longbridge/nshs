function* n(): Generator<number> { let i = 0; try { while (true) yield i++; } finally { console.log("done"); } }
const [x, , y] = n(); console.log(x, y);
const [h, ...t] = new Set([1, 2, 3]); console.log(h, t);
const [[k, v]] = new Map([["a", 1]]); console.log(k, v);
let p = 0, q = 0; [p, q] = new Set([5, 6]); console.log(p, q);
const [o = 9] = new Set<number>(); console.log(o);
const [c1, c2] = "hi"; console.log(c1, c2);
