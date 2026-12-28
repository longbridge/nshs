// Instances of generic classes used as others whose type arguments they
// convert to (Map, Set, Promise).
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
const dogs = new Map<string, Dog>([["a", new Dog("a")]]);
const animals: Map<string, Animal> = dogs;
console.log(animals.get("a")!.speak(), animals === dogs, animals.size);
animals.set("b", new Dog("b"));
for (const [k, v] of dogs) console.log(k, v.bark());
animals.forEach((v, k) => console.log(k, v.name));
const ds = new Set<Dog>([new Dog("s")]);
const as: Set<Animal> = ds;
for (const a of as) console.log(a.speak());
const ro: ReadonlyMap<string, Animal> = dogs;
console.log([...ro.keys()].join(), [...ro.values()].map((v) => v.speak()).join());
const rs: ReadonlySet<Animal> = ds;
console.log(rs.size);
const pd: Promise<Dog> = Promise.resolve(new Dog("p"));
const pa: Promise<Animal> = pd;
pa.then((a) => console.log(a.speak(), pa === (pd as unknown)));
class Box<T> {
  constructor(public v: T) {}
  get(): T {
    return this.v;
  }
  set(v: T) {
    this.v = v;
  }
}
const bd = new Box(new Dog("x"));
const ba: Box<Animal> = bd;
console.log(ba.get().speak(), ba.v.name);
function first(m: Map<string, Animal>) {
  return m.get("a");
}
console.log(first(dogs)?.speak());
interface Pt {
  x: number;
}
interface Pt3 {
  x: number;
  y: number;
}
const mp = new Map<string, Pt3>([["k", { x: 1, y: 2 }]]);
const mq: Map<string, Pt> = mp;
console.log(mq.get("k")!.x);
const mu: Map<string, number | string> = new Map<string, number>([["n", 1]]);
console.log(mu.get("n"));
const wm = new WeakMap<Animal, Dog>();
const wa: WeakMap<Animal, Animal> = wm;
console.log(wa.has(new Animal("q")));
