// The rest of an optional chain has the object of its `?.`, and a variable
// that closures assign is narrowed for a parameter that may be missing.
const each = (m?: Map<string, number>) => {
  m?.forEach((v, k) => {
    m.set(k, v + 1);
  });
  return m?.get("a");
};
console.log(each(new Map([["a", 1]])), each());
const replaced = (s?: string) => s?.replace(/a/g, () => s.length + "");
console.log(replaced("aba"), replaced());
const joined = (s?: string) => s?.concat(s.length + "");
console.log(joined("aba"), joined());

class Node2 {
  next: Node2 | null = null;
  constructor(readonly v: number) {}
  add(n: number) {
    return this.v + n;
  }
}
const list = new Node2(1);
list.next = new Node2(2);
console.log(list.next?.add(list.next.v));

const maybe = (n?: number) => n;
const text = (s?: string) => s ?? "none";
function run() {
  let timer: number | null = null;
  let name: string | null = null;
  let at: Node2 | undefined = list;
  const go = () => {
    const before = timer ? maybe(timer) : "none";
    if (timer !== null) clearTimeout(timer);
    timer = 5;
    if (name) return `${before} ${text(name)}`;
    name = "n";
    at = at?.next ?? undefined;
    return `${before} ${at?.add(at.v)}`;
  };
  console.log(go(), go());
}
run();
