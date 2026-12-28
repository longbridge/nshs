// What is written through another instance of a generic class is checked against
// the object's own type arguments, and what is read through one it was cast to.
class Animal {
  constructor(public name: string) {}
}
class Dog extends Animal {
  bark() {
    return "BARK";
  }
}
class Cat extends Animal {}
const dogs = new Map<string, Dog>();
const animals: Map<string, Animal> = dogs;
try {
  animals.set("c", new Cat("c"));
} catch (e) {
  console.log(e.message);
}
const all = new Map<string, Animal>([
  ["d", new Dog("d")],
  ["c", new Cat("c")],
]);
const asDogs = all as Map<string, Dog>;
console.log(asDogs.get("d")!.bark(), asDogs.size);
try {
  console.log(asDogs.get("c")!.name);
} catch (e) {
  console.log(e.message);
}
