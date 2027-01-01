// What `Object.defineProperty` says of a property is what is read back, and
// what `Reflect` and `delete` go by.

function show(o: object, key: string | symbol | number): void {
  const d = Object.getOwnPropertyDescriptor(o, key);
  if (d === undefined) return console.log("none");
  const value = d.get === undefined && d.set === undefined ? JSON.stringify(d.value) : "accessor";
  console.log(value, d.writable, d.enumerable, d.configurable);
}
function attempt(f: () => unknown): void {
  try {
    console.log(f());
  } catch (e) {
    console.log((e as Error).name);
  }
}

// A new property: what is not said is `false`.
const fixed = {};
Object.defineProperty(fixed, "n", { value: 42, writable: false, configurable: false, enumerable: true });
show(fixed, "n");
console.log(Reflect.set(fixed, "n", 7), Reflect.deleteProperty(fixed, "n"), Reflect.get(fixed, "n"));
attempt(() => ((fixed as any).n = 1));
attempt(() => delete (fixed as any).n);
console.log(Object.keys(fixed).join(), JSON.stringify(fixed));

const plain = {};
Object.defineProperty(plain, "n", { value: 42 });
show(plain, "n");
const hidden = {};
Object.defineProperty(hidden, "n", { value: 42, enumerable: false });
console.log(
  Object.getOwnPropertyDescriptor(hidden, "n")?.enumerable,
  Object.prototype.propertyIsEnumerable.call(hidden, "n"),
  hidden.propertyIsEnumerable("n"),
  Object.prototype.propertyIsEnumerable.call(hidden, "m"),
);
const free = {};
Object.defineProperty(free, "n", { value: 42, writable: true, configurable: true, enumerable: true });
show(free, "n");
console.log(Reflect.set(free, "n", 7), Reflect.get(free, "n"), Reflect.deleteProperty(free, "n"), Reflect.get(free, "n"));

// An existing one keeps what is not said, its value and its place too.
const some: any = {};
some.a = 1;
some.b = 2;
some.c = 3;
Object.defineProperty(some, "b", { writable: false });
show(some, "b");
Object.defineProperty(some, "b", { value: 5 });
show(some, "b");
Object.defineProperty(some, "a", { enumerable: false });
show(some, "a");
console.log(Object.keys(some).join());
Object.defineProperty(some, "a", { enumerable: true });
console.log(Object.keys(some).join(), JSON.stringify(some));
delete some.b;
some.b = 6;
show(some, "b");

// What cannot change.
const locked = {};
Object.defineProperty(locked, "x", { value: 1, writable: true });
attempt(() => Object.defineProperty(locked, "x", { configurable: true }) === locked);
attempt(() => Object.defineProperty(locked, "x", { enumerable: true }) === locked);
attempt(() => Object.defineProperty(locked, "x", { get: () => 1 }) === locked);
attempt(() => Object.defineProperty(locked, "x", { value: 2 }) === locked);
attempt(() => Object.defineProperty(locked, "x", { value: 3, writable: false }) === locked);
attempt(() => Object.defineProperty(locked, "x", { value: 3 }) === locked);
attempt(() => Object.defineProperty(locked, "x", { value: 4 }) === locked);
attempt(() => Object.defineProperty(locked, "x", { writable: true }) === locked);
console.log(Reflect.defineProperty(locked, "x", { value: 4 }), Reflect.defineProperty(locked, "x", { value: 3 }));
show(locked, "x");
attempt(() => Object.defineProperty({}, "x", { get: () => 1, value: 2 } as PropertyDescriptor));

// Accessors.
const from: any = {};
let held = 1;
const get = (): number => held;
Object.defineProperty(from, "v", { get, configurable: true });
show(from, "v");
console.log(Object.getOwnPropertyDescriptor(from, "v")?.get === get, Reflect.set(from, "v", 3));
Object.defineProperty(from, "v", { set(x: number) { held = x; } });
from.v = 8;
console.log(from.v, Object.keys(from).length);
Object.defineProperty(from, "v", { enumerable: true });
from.v = 9;
console.log(from.v, Object.keys(from).join());
Object.defineProperty(from, "v", { value: 1 });
show(from, "v");

// Of objects sealed and frozen.
const sealed = Object.seal({ n: 42 });
console.log(Object.isSealed(sealed));
show(sealed, "n");
const frozen = Object.freeze({ n: 42 });
show(frozen, "n");
attempt(() => Object.defineProperty(frozen, "m", { value: 1 }));
attempt(() => Object.defineProperty(frozen, "n", { value: 1 }));
attempt(() => Object.defineProperty(frozen, "n", { value: 42 }) === frozen);
console.log(Reflect.defineProperty(frozen, "m", { value: 1 }), Reflect.deleteProperty(sealed, "n"));

// Symbols, several properties, and copies made with descriptors.
const id = Symbol("id");
const marked = {};
Object.defineProperty(marked, id, { value: 42, enumerable: true });
const all = Object.getOwnPropertyDescriptors(marked);
console.log(Object.getOwnPropertySymbols(all).length, Object.getOwnPropertyDescriptor(marked, id)?.value);
const copy = Object.defineProperties({}, Object.getOwnPropertyDescriptors(fixed));
show(copy, "n");

// Of arrays and strings.
const list: number[] = [];
show(list, "length");
Object.defineProperty(list, list.length, { value: 42, writable: true, enumerable: true, configurable: true });
console.log(list.length, list[0], JSON.stringify(list));
Object.defineProperty(list, 0, { value: 43 });
Object.defineProperty(list, "1", { value: 44, writable: true, enumerable: true, configurable: true });
console.log(list.length, list.join(), JSON.stringify(list), Object.keys(list).join());
show(list, 0);
show(list, 5);
Object.defineProperty(list, "length", { value: 1 });
console.log(list.join());
Object.defineProperty(list, 0, { value: 1, writable: false });
show(list, 0);
console.log(Reflect.set(list, 0, 9), list[0]);
const words: string[] = ["a"];
Object.defineProperty(words, 1, { value: "b", writable: true, enumerable: true, configurable: true });
console.log(words.join());
const bytes = new Uint8Array(2);
Object.defineProperty(bytes, 1, { value: 7, writable: true, enumerable: true, configurable: true });
console.log(bytes.join());
show(bytes, 1);
console.log(Object.prototype.hasOwnProperty.call("abc", 1), Object.prototype.hasOwnProperty.call("abc", 3));

// Of a class.
class Point {
  x = 1;
  constructor() {
    Object.defineProperty(this, "x", { value: 2, writable: false });
  }
}
const point = new Point();
show(point, "x");
console.log(point.x, Reflect.set(point, "x", 3), point.x, JSON.stringify(point));

// A dictionary.
const record: Record<string, number> = { a: 1 };
Object.defineProperty(record, "b", { value: 2, enumerable: true });
show(record, "b");
console.log(JSON.stringify(record), Reflect.set(record, "b", 3), record.b);
