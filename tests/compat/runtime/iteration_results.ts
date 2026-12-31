// The results of iterators have `value`, then `done`.
function* g() { yield 1; return 2; }
const it = g(); console.log(JSON.stringify(it.next()), Object.keys(it.next()), JSON.stringify(it.next()), it.next(), Object.keys(it.next()));
console.log(g().next());
const a = [1, 2][Symbol.iterator](); console.log(a.next(), Object.keys(a.next()), a.next(), Object.keys(a.next()), JSON.stringify(a.next()));
console.log(new Map([[1, 2]]).entries().next(), new Set([1]).values().next(), "ab"[Symbol.iterator]().next());
const s = new Set([1]).keys(); s.next(); console.log(s.next(), JSON.stringify(s.next()));
console.log([5].entries().next(), "a1b2".matchAll(/\d/g).next().value![0]);
async function* ag() { yield 1; return 5; }
(async () => { const i = ag(); console.log(await i.next(), JSON.stringify(await i.next()), await i.next(), Object.keys(await i.next()));
 const j = ag(); console.log(await j.return(7), await j.next());
})();
const r = g(); r.next(); console.log(r.return(9), r.next());
const mi = new Map([[1, 2]])[Symbol.iterator](); mi.next(); console.log(mi.next());
const h: any = g(); console.log(h.next(), Object.keys(h.next()), h.next());
const w: any = [1].values(); console.log(w.next(), Object.keys(w.next()), w.next());
