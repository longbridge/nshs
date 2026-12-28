// Objects converted to other object types while accessors have the names of
// their properties.
{
  class Acc {
    get x() {
      return 0;
    }
    get translateX() {
      return 1;
    }
    get k() {
      return "k";
    }
    get shape() {
      return 1;
    }
  }
  class Acc2 {
    get y() {
      return 0;
    }
    get translateY() {
      return 1;
    }
    get a() {
      return "k";
    }
  }
  const nested: { o: { x: number } } & { o: { y: number } } = { o: { x: 1, y: 2 } };
  console.log(nested.o.x + nested.o.y);
  function q(init: Record<string, string> | Iterable<[string, string]>) {
    return Symbol.iterator in init ? "it" : Object.keys(init).join();
  }
  const obj = { k: "v" };
  console.log(q(obj), q({ a: "1" }));
  type Step =
    | { scale: number }
    | { translateX: number | Acc }
    | { translateY: number | Acc };
  function steps(top: boolean, d: number): Step[] {
    const slide = top ? { translateY: d } : { translateX: d };
    return [{ scale: 0.96 }, slide];
  }
  const show = (s: Step) =>
    "translateX" in s
      ? `x${s.translateX}`
      : "translateY" in s
        ? `y${s.translateY}`
        : `s${s.scale}`;
  console.log(steps(true, 4).map(show).join(" "), steps(false, -4).map(show).join(" "));
  const r: Record<string, string> | null = obj;
  console.log(r.k);
}
{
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
  class Other implements Shape {
    s = 1;
    area() {
      return 1;
    }
  }
  interface Slot {
    shape: Shape;
  }
  class SqSlot {
    shape: Sq = new Sq(1);
  }
  class Acc {
    get shape(): Shape {
      return new Other();
    }
  }
  function put(s: Slot, v: Shape) {
    s.shape = v;
  }
  const sl = new SqSlot();
  put(sl, new Sq(7));
  console.log(sl.shape.area());
  function get(s: Slot) {
    return s.shape.area();
  }
  console.log(get(new Acc()), get(sl));
}
{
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
  class Other implements Shape {
    s = 1;
    area() {
      return 1;
    }
  }
  interface Holder {
    readonly shape: Shape;
    items: Shape[];
    opt?: Shape | null;
  }
  class SqHolder {
    shape: Sq = new Sq(1);
    items: Sq[] = [this.shape];
  }
  class Acc {
    get shape(): Shape {
      return new Other();
    }
    get items(): number {
      return 1;
    }
    get label() {
      return 1;
    }
    get area() {
      return 1;
    }
  }
  function get(s: Holder) {
    return (
      s.shape.area() + s.items.map((i) => i.area() + (i.label ?? "-")).join() + s.opt
    );
  }
  console.log(get(new SqHolder()));
}
export {};
