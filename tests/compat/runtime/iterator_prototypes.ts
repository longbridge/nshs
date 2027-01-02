// Capture before a call, then borrow from another iterator of the same kind.
export {};
const map = new Map<string, number>([["x", 1], ["y", 2]]);
const set = new Set([3, 4]);
const array = [5, 6];
const mp = Object.getPrototypeOf(map.keys());
const sp = Object.getPrototypeOf(set.values());
const ap = Object.getPrototypeOf(array.entries());
console.log(mp === Object.getPrototypeOf(map.entries()), sp === Object.getPrototypeOf(set.keys()));
console.log(ap === Object.getPrototypeOf(array.values()), mp === sp, sp === ap, mp === ap);
for (const p of [mp, sp, ap]) {
  console.log(Object.getOwnPropertyNames(p), "next" in p, "return" in p, "throw" in p);
  const d = Object.getOwnPropertyDescriptor(p, "next");
  console.log(d?.value === p.next, d?.writable, d?.configurable, d?.enumerable, typeof p.return);
}
const next = mp.next;
const values = map.values();
console.log(Reflect.apply(next, values, []), next.call(values), next.call(values));
console.log(sp.next.call(set.entries()), ap.next.call(array.keys()));

function rejects(f: Function, receiver: object): boolean {
  try { Reflect.apply(f, receiver, []); } catch (e) { return e instanceof TypeError; }
  return false;
}
console.log(rejects(next, set.keys()), rejects(sp.next, map.keys()), rejects(ap.next, set.values()));
console.log(rejects(next, array.values()), rejects(next, mp), rejects(next, { kind: "Map Iterator", next() { return 1; } }));
function* ordinary(): Generator<number> { yield 7; }
const g = ordinary();
console.log(rejects(next, g), g.next());
