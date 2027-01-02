// Unlike JavaScript, a write through `unknown` cannot change a field's type.
export {};
interface View {
  width: unknown;
  active: unknown;
  id: number;
}
class Item implements View {
  kind: "item" = "item";
  width = 1;
  active = true;
  id = 2;
}
class WithAccessor {
  width = 3;
  id = 4;
  state = false;
  get kind(): "other" { return "other"; }
  get active() { return this.state; }
  set active(value: boolean) { this.state = value; }
}
function reject(view: View) {
  try {
    view.width = "wide";
  } catch (e) {
    console.log(e instanceof TypeError, view.width);
  }
  try {
    view.active = 1;
  } catch (e) {
    console.log(e instanceof TypeError, view.active);
  }
}
const item = new Item();
reject(item);
console.log(item.width, item.active);
const other = new WithAccessor();
reject(other);
console.log(other.width, other.state);
const typed: { width: number; active: boolean; id: number } =
  { width: 5, active: false, id: 6 };
reject(typed);
console.log(typed.width, typed.active);

// A wider property must not invalidate narrowing by a class tag.
function active(v: Item | WithAccessor) {
  return v.kind === "item" ? v.active : v.state;
}
const tagged: { id: number; kind: unknown } = item;
try {
  tagged.kind = "other";
} catch (e) {
  console.log(e instanceof TypeError, item.kind);
}
console.log(active(item), active(other));

// The object behind a view can be a different instance of a generic class.
class Box<T, U> {
  stored: T;
  constructor(value: T) { this.stored = value; }
  get value(): T { return this.stored; }
  set value(v: T) { this.stored = v; }
  other(x: U) {}
}
interface Slot {
  get value(): unknown;
  set value(v: unknown);
  other(x: unknown): void;
}
const box = new Box<number, number>(1);
const wide: Box<number, unknown> = box;
const slot: Slot = wide;
slot.value = 3;
console.log(slot.value, box.value);
try {
  slot.value = "wrong";
} catch (e) {
  console.log(e instanceof TypeError, box.value);
}
