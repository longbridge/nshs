// Objects given to typed arrays and properties through `any`, where the code
// that names the properties comes before or after the values become `any`.
interface Item {
  name: string;
  size?: number;
}
class Inner {
  list: Item[] = [];
  best?: Item;
}
class Outer {
  inner = new Inner();
  names = () => this.inner.list.map((i) => i.name + (i.size ?? "")).join();
}
function early(x: any) {
  x.inner.list.push({ name: "early", extra: true });
}
const outer = new Outer();
early(outer);
const dyn: any = outer;
late(dyn);
function late(x: any) {
  const { inner } = x;
  inner.best = { size: 2, name: "best" };
  const { list } = inner;
  list.push({ size: 1, name: "late" });
}
console.log(outer.names(), outer.inner.best?.name, outer.inner.best?.size);

// A property written by a computed name.
interface Slots {
  left?: Item;
  right?: Item;
}
const slots: Slots = {};
const put = (to: any, side: string, item: any) => {
  to[side] = item;
};
put(slots, "left", { size: 3, name: "l" });
put(slots, "right", JSON.parse('{"name":"r"}'));
console.log(slots.left?.name, slots.left?.size, slots.right?.name, slots.right?.size);
