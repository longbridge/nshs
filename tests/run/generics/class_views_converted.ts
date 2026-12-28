// The same of a user's classes, with values of another representation, of
// subclasses, in unions and async code.
class Animal {
  constructor(public name: string) {}
  speak() {
    return "?";
  }
}
class Dog extends Animal {
  speak() {
    return "woof " + this.name;
  }
  bark() {
    return "BARK";
  }
}
class Stack<T> {
  private items: T[] = [];
  count = 0;
  last: T | undefined = undefined;
  static made = 0;
  constructor(first: T) {
    this.push(first);
    Stack.made++;
  }
  push(x: T): this {
    this.items.push(x);
    this.last = x;
    this.count++;
    return this;
  }
  pop(): T | undefined {
    this.count--;
    return this.items.pop();
  }
  get top(): T {
    return this.items[this.items.length - 1];
  }
  set top(x: T) {
    this.items[this.items.length - 1] = x;
  }
  map<R>(f: (x: T, i: number) => R): Stack<R> {
    const s = new Stack<R>(f(this.items[0], 0));
    for (let i = 1; i < this.items.length; i++) s.push(f(this.items[i], i));
    return s;
  }
  each(f: (x: T) => void) {
    this.items.forEach(f);
  }
  same(o: Stack<T>): boolean {
    return o.count === this.count && o.items.length === this.items.length;
  }
  [Symbol.iterator](): Iterator<T> {
    return this.items[Symbol.iterator]();
  }
  fill(x: T, n = 2) {
    for (let i = 0; i < n; i++) this.push(x);
    return n;
  }
}
class Tagged<T> extends Stack<T> {
  tag = "t";
  push(x: T): this {
    this.tag += "+";
    super.push(x);
    return this;
  }
}
const nums = new Stack(1);
const mixed: Stack<number | string> = nums;
mixed.push(2);
nums.push(3);
console.log(mixed.count, mixed.last, mixed.top, nums.count, mixed === (nums as unknown));
mixed.count++;
mixed.count += 2;
console.log(nums.count, mixed.count--);
mixed.count -= 2;
console.log(nums.count);
mixed.top = 9;
console.log(nums.top, [...mixed].join());
const strs = mixed.map((x, i) => typeof x + i);
console.log([...strs].join());
mixed.each((x) => console.log(typeof x));
console.log(mixed.fill(4), mixed.fill(5, 1), nums.count, mixed.pop());
console.log(mixed.same(mixed), nums.same(nums));
const td = new Tagged<Dog>(new Dog("a"));
const ta: Tagged<Animal> = td;
const sa: Stack<Animal> = td;
const sa2: Stack<Animal> = ta;
sa.push(new Dog("b"));
ta.push(new Dog("c"));
sa2.push(new Dog("d"));
console.log(td.tag, ta.tag, sa.count, sa.top.speak(), sa2 === sa, td.top.bark());
class DogBox extends Stack<Dog> {
  good() {
    return this.top.bark();
  }
}
const db = new DogBox(new Dog("z"));
const ab: Stack<Animal> = db;
ab.push(new Dog("y"));
console.log(db.good(), ab.count);
const u: Stack<Animal> | string[] = Math.random() < 2 ? td : [];
if (u instanceof Stack) console.log("stack", u.count);
else console.log("arr", u.length);
function isS(x: unknown) {
  return x instanceof Stack;
}
console.log(isS(sa));
const arrs: Stack<Animal>[] = [td, db, new Stack<Animal>(new Animal("w"))];
for (const s of arrs) console.log(s.top.speak(), s.count);
const m = new Map<string, Stack<Dog>>([["k", td]]);
const mm: Map<string, Stack<Animal>> = m;
console.log(mm.get("k")!.top.speak(), mm.get("k") === ta);
const fs: (s: Stack<Animal>) => string = (s) => s.top.name;
console.log(fs(td), [td, db].map(fs).join());
class Node2<T> {
  next: Node2<T> | null = null;
  constructor(public v: T) {}
}
const n1 = new Node2(1);
n1.next = new Node2(2);
let nn: Node2<number | null> | null = n1;
let sum = 0;
while (nn) {
  sum += nn.v ?? 0;
  nn = nn.next;
}
console.log(sum);
async function get(): Promise<Dog> {
  return new Dog("async");
}
async function use(): Promise<Animal> {
  const p: Promise<Animal | null> = get();
  const a = await p;
  console.log(a?.speak());
  return get();
}
use()
  .then((a) => console.log(a.name))
  .finally(() => console.log("fin"));
Promise.all([get(), use()]).then((xs) => console.log(xs.map((x) => x.name).join()));
const bs = new Set(["a", "b"] as const);
const ss: ReadonlySet<string> = bs;
console.log(ss.has("a"), ss.has("zz"), [...ss].length);
export {};
