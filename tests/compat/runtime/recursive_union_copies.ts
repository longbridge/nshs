// A type that refers to itself among others, its arrays copied.
export {};
type Item = { kind: "leaf" } | { label?: string; children?: readonly (Item | null)[] };
type Cell = Item | null;
function clone(nodes: readonly Cell[]): Cell[] { return nodes.map((n): Cell => { if (!n || "kind" in n) return n; return n.children ? { ...n, children: clone(n.children) } : n; }); }
console.log(JSON.stringify(clone([null, { label: "a", children: [{ kind: "leaf" }, { label: "b" }] }])));
type Leaf = { kind: "leaf" };
type Group = { label?: string; children?: readonly (Leaf | Group | null)[] };
type Entry = Leaf | Group | null;
function copy(nodes: readonly Entry[]): Entry[] {
  return nodes.map((n): Entry => { if (!n || "kind" in n) return n; return n.children ? { ...n, children: copy(n.children) } : n; });
}
console.log(JSON.stringify(copy([null, { label: "a", children: [{ kind: "leaf" }, { label: "b" }] }])));
type T = { v: number; kids?: readonly T[] };
function inc(t: T): T { return { ...t, v: t.v + 1, kids: t.kids?.map(inc) }; }
console.log(JSON.stringify(inc({ v: 1, kids: [{ v: 2 }] })));
