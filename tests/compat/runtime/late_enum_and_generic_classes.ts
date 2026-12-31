// Enums and generic classes first used by what entries need.
enum Level { Low = 1, High = "h" }
class Node2<T> { static made = 0; next: Node2<T> | null = null; constructor(public v: T) { Node2.made++; } *walk(): IterableIterator<T> { let n: Node2<T> | null = this; while (n) { yield n.v; n = n.next; } } }
class Chain { head() { const a = new Node2<Level>(Level.Low); a.next = new Node2<Level>(Level.High); return a; } }
interface Walks { head(): { walk(): Generator<Level>; v: Level } }
function use(u: unknown) { const w = u as Walks; const h = w.head(); console.log([...h.walk()], h.v, Node2.made); }
use(new Chain());
function local<T>(x: T) { let count = 0; class In<U> { static tag = ["t" + ++count].map((s) => s + "!"); constructor(public a: T, public b: U) {} } const i = new In(x, 1); const j = new In(x, "s"); return [In.tag.join(), i.b, j.b, count]; }
console.log(local("q"), local(3));
const K = class<T> { static items = [3, 1, 2].sort((a, b) => a - b); constructor(public v: T) {} };
console.log(K.items, new K("v").v, new K(1).v);
