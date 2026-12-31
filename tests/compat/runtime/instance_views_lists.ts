// Iterable generic classes used as others of their instances.
export {};
class Node2<T> { next: Node2<T> | null = null; constructor(public value: T) {} }
class List<T> implements Iterable<T> { head: Node2<T> | null = null; size = 0;
  push(v: T) { const n = new Node2(v); if (!this.head) this.head = n; else { let c = this.head; while (c.next) c = c.next; c.next = n; } this.size++; return this; }
  *[Symbol.iterator](): Iterator<T> { let c = this.head; while (c) { yield c.value; c = c.next; } }
  map<U>(f: (v: T) => U): List<U> { const l = new List<U>(); for (const v of this) l.push(f(v)); return l; }
  static from<T>(a: T[]) { const l = new List<T>(); a.forEach((x) => l.push(x)); return l; } }
const l: List<any> = List.from<any>(["a", "bb"]);
const u: unknown = l;
const sl = u as List<string>;
console.log(sl.map((x) => x.length).size, [...sl], [...sl.map((x) => x + "!")]);
let c = sl.head; while (c) { console.log(c.value.toUpperCase()); c = c.next; }
sl.push("ccc"); console.log([...l], l.size);
class Animal { name = "a"; } class Dog extends Animal { bark() { return "w" + this.name; } }
const dogs = List.from<Animal>([new Dog()]) as unknown as List<Dog>;
for (const d of dogs) console.log(d.bark());
const f = ((x: List<Dog>) => [...x].map((d) => d.bark())) as (x: List<Animal>) => string[];
console.log(f(List.from<Animal>([new Dog(), new Dog()])));
const f2 = ((x: List<Dog>) => x.head!.value.bark()) as unknown as (x: List<any>) => string;
console.log(f2(List.from<any>([new Dog()])));
class Signal<T> { private subs: ((v: T) => void)[] = []; constructor(private v: T) {} get value() { return this.v; } set value(v: T) { this.v = v; this.subs.forEach((s) => s(v)); } subscribe(f: (v: T) => void) { this.subs.push(f); return () => { this.subs = this.subs.filter((x) => x !== f); }; } }
const sigs: Signal<any>[] = [new Signal(1), new Signal("s"), new Signal<any>({ a: 1 })];
const s0 = sigs[0] as Signal<number>; const off = s0.subscribe((v) => console.log("s0", v + 1)); s0.value = 5; s0.value++; off(); s0.value = 0; console.log(sigs[0].value);
const s1 = sigs[1] as Signal<string>; s1.subscribe((v) => console.log(v.length)); sigs[1].value = "xyz";
const reg: Record<string, unknown> = { s: sigs[2] }; const s2 = reg.s as Signal<{ a: number }>; console.log(s2.value.a);
function isSig(x: unknown): x is Signal<unknown> { return x instanceof Signal; }
function unwrap<T>(x: T | Signal<T>): T { return isSig(x) ? (x as unknown as Signal<T>).value : x as T; }
console.log(unwrap(s0), unwrap(3), unwrap<string>(sigs[1]));
