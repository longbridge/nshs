// Maps and sets iterated, by loops, spreads and `forEach`: also those of
// classes made of them, and while they are changed.
class M<K, V> extends Map<K, V> { entries(): any { throw new Error("entries"); } keys(): any { throw new Error("keys"); } }
class T<V> extends Set<V> { values(): any { throw new Error("values"); } forEach(f: any): void { super.forEach((a, b, s) => f(a, b, s === this)); } }
const m = new M<string, number>([["a", 1], ["b", 2]]);
for (const [k, v] of m) console.log(k, v);
console.log([...m].length, new Map(m).size, JSON.stringify(Object.fromEntries(m)));
const t = new T<number>([3, 1, 2]);
console.log([...t].join(), Math.max(...t), Array.from(t, (x) => x * 2).join());
t.forEach((a: any, b: any, c: any) => console.log(a, b, c));
const s = new Set<number>([1, 2, 3, 4]);
s.forEach((x) => { console.log(x); if (x < 3) { s.delete(x + 1); s.add(x + 10); } });
s.forEach((x) => { if (x === 1) s.clear(); if (s.size === 0 && x === 1) s.add(99); console.log("c", x); });
console.log(Object.prototype.toString.call(s[Symbol.iterator]()), Object.prototype.toString.call(m[Symbol.iterator]()), Object.prototype.toString.call(new Map().entries()));
const it = new Set([1, 2]).values(); console.log(it.next(), [...it], it.next());
const big = new Set<number>(); for (let i = 0; i < 100; i++) big.add(i);
let n = 0; for (const x of big) { n += x; if (x % 2) big.delete(x); if (x === 50) for (let i = 0; i < 80; i++) big.delete(i); if (x < 90 && x > 80) big.add(1000 + x); } console.log(n, big.size);
n = 0; big.forEach((x) => { n += x; big.delete(x); if (x < 1005) big.add(x + 1000); }); console.log(n, big.size);
try { s.forEach(() => { throw new Error("in"); }); } catch (e) { console.log((e as Error).message); }
