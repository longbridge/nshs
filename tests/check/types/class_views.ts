class Animal {
  constructor(public name: string) {}
}
class Dog extends Animal {
  bark() {
    return "BARK";
  }
}
class Box<T> {
  constructor(public v: T) {}
  cb: ((x: T) => void) | null = null;
}
const m: Map<string, Dog> = new Map<string, Animal>();
const b: Box<Animal> = new Box<Dog>(new Dog("a"));
const p: Promise<number> = Promise.resolve("a");
const s: Set<string> = new Set<string | number>();
