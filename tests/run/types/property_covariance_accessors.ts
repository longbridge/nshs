// Properties of class types for those of interfaces, whose names are
// accessors' of another class.
// The same with properties that are accessors (`shape` is one of `Acc`).
class Acc {
  get shape(): number {
    return 1;
  }
  set shape(v: number) {}
  get items(): number {
    return 2;
  }
}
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
  return s.shape.area() + s.items[0].area();
}
const sl = new SqSlot();
console.log(put(sl, new Sq(7)), sl.shape.s, new Acc().shape, new Acc().items);
const lit = { shape: new Sq(3), items: [new Sq(4)] };
console.log(put(lit, new Sq(1)), lit.shape.s);
export {};
