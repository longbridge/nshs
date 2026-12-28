// A property of a class type for one of its interface's, of arrays likewise.
// Fields of an interface's interface types, of classes with subclasses.
interface Shape {
  area(): number;
  label?: string;
}
class Sq implements Shape {
  constructor(public s: number) {}
  area() {
    return this.s * this.s;
  }
}
class Rect implements Shape {
  label = "r";
  constructor(
    public w: number,
    public h: number,
  ) {}
  area() {
    return this.w * this.h;
  }
}
interface Holder {
  readonly shape: Shape;
  items: Shape[];
  opt?: Shape | null;
}
class SqHolder {
  readonly shape: Sq;
  items: Sq[] = [];
  constructor(n: number) {
    this.shape = new Sq(n);
    this.items.push(this.shape);
  }
}
class RectHolder implements Holder {
  shape: Rect = new Rect(2, 3);
  items: Rect[] = [new Rect(1, 1)];
  opt = null;
}
function total(h: Holder): string {
  return (
    h.shape.area() +
    ":" +
    h.items.map((i) => i.area() + (i.label ?? "-")).join() +
    ":" +
    (h.opt === null)
  );
}
console.log(total(new SqHolder(3)), total(new RectHolder()));
const o = { shape: new Sq(5), items: [new Rect(4, 4)] };
console.log(total(o));
// Written through the interface.
interface Slot {
  shape: Shape;
}
class SqSlot {
  shape: Sq = new Sq(1);
}
function put(s: Slot, v: Shape) {
  s.shape = v;
}
const sl = new SqSlot();
put(sl, new Sq(7));
console.log(sl.shape.area());
export {};
