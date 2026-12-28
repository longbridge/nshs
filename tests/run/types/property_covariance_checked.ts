// A value written through an interface to a property of a class type is
// checked (TypeScript does not check).
interface Shape {
  area(): number;
}
class Sq implements Shape {
  constructor(public s: number) {}
  area() {
    return this.s * this.s;
  }
}
class Tri implements Shape {
  area() {
    return 0.5;
  }
}
interface Slot {
  shape: Shape;
  items: Shape[];
}
class SqSlot {
  shape: Sq = new Sq(1);
  items: Sq[] = [new Sq(2)];
}
function put(s: Slot, v: Shape) {
  s.shape = v;
}
function puti(s: Slot, v: Shape[]) {
  s.items = v;
}
const sl = new SqSlot();
try {
  put(sl, new Tri());
  console.log("stored");
} catch (e) {
  console.log(e.name, e.message);
}
try {
  puti(sl, [new Tri()]);
  console.log("stored");
} catch (e) {
  console.log(e.name, e.message);
}
try {
  puti(sl, [new Sq(9)]);
  console.log("stored");
} catch (e) {
  console.log(e.name, e.message);
}
console.log(sl.shape.s, sl.items[0].s);
export {};
