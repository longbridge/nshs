// A `Map` (and a `Set`) changed while it is iterated: what is added is
// visited, what is deleted is not, wherever the entries are kept meanwhile.
const m = new Map<number, string>();
for (let i = 0; i < 6; i++) m.set(i, `v${i}`);
const seen: number[] = [];
let next = 100;
for (const k of m.keys()) {
  seen.push(k);
  m.delete(k);
  if (next < 140) m.set(next++, "new");
}
console.log(seen.length, seen[0], seen[6], seen[seen.length - 1], m.size);

const s = new Set<string>(["1", "2", "3"]);
const out: string[] = [];
s.forEach((x: string): void => {
  out.push(x);
  s.delete(x);
  if (Number(x) < 40) s.add(String(Number(x) + 3));
});
console.log(out.join(","), s.size);

// Cleared and filled again under an iteration.
const c = new Map<string, number>([["a", 1], ["b", 2], ["c", 3]]);
const got: string[] = [];
for (const [k, v] of c) {
  got.push(k + v);
  if (k === "b") {
    c.clear();
    c.set("x", 7).set("y", 8).set("z", 9);
  }
}
console.log(got.join(","));

// Two iterations at different places, and one begun later, while most
// entries go.
const big = new Map<number, number>();
for (let i = 0; i < 1000; i++) big.set(i, i * 2);
const first = big.entries();
const second = big.values();
for (let i = 0; i < 10; i++) first.next();
for (let i = 0; i < 500; i++) second.next();
for (let i = 0; i < 1000; i++) if (i % 100 !== 7) big.delete(i);
const third = big.keys();
third.next();
for (let i = 2000; i < 2100; i++) big.set(i, i);
for (let i = 2000; i < 2098; i++) big.delete(i);
console.log(JSON.stringify([...first]));
console.log(JSON.stringify([...second]));
console.log(JSON.stringify([...third]));
console.log(big.size, big.get(107), big.get(108), big.has(2099));

// A key deleted and set again goes last; a finished iteration stays so.
const again = new Map<string, number>([["a", 1], ["b", 2]]);
const it = again.keys();
again.delete("a");
again.set("a", 3);
console.log(JSON.stringify([it.next(), it.next(), it.next()]));
again.set("late", 1);
console.log(JSON.stringify(it.next()), [...again.keys()].join());
console.log(again, new Set<number>([1, 2, 3]));
