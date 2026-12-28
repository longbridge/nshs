// Object literals whose functions name the constant being declared.
interface Mod {
  run: () => number;
  name?: string;
}
let count = 0;
function use(m: Mod): number {
  count++;
  return count < 3 ? m.run() : count;
}
const m = { run: () => use(m) };
console.log(m.run());
const n = { name: "n", run: () => use(n), size: 3 };
console.log(n.run(), n.size);
function wrap() {
  const h = { run: () => use(h), tag: "t" };
  return h.run() + h.tag;
}
console.log(wrap());
const list = { items: [1, 2], total: (): number => list.items.length };
console.log(list.total());
const k = {
  run() {
    return use(k);
  },
};
console.log(k.run());
