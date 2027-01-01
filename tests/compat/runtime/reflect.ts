// The functions of `Reflect`.
export {};
class Point {
  tag?: string;
  x: number;
  y: number;
  constructor(x: number, y: number) { this.x = x; this.y = y; }
  get sum(): number { return this.x + this.y; }
  get twice(): number { return this.x * 2; }
  set twice(v: number) { this.x = v / 2; }
  plus(n: number): number { return this.x + n; }
}

// Calls.
console.log(Reflect.apply(Math.max, undefined, [1, 5, 3]), Reflect.apply((a: number, b: string) => b + a, null, [1, "n"]));
function area(this: { w: number }, h: number): number { return this.w * h; }
console.log(Reflect.apply(area, { w: 3 }, [4]));
const anyFn: any = (...xs: number[]) => xs.length;
console.log(Reflect.apply(anyFn, undefined, [1, 2, 3]));
const point = new Point(1, 2);
console.log(Reflect.apply(point.plus, new Point(10, 0), [5]));
const like: any = { length: 1, 0: 7 };
console.log(Reflect.apply(area, { w: 3 }, like), Reflect.apply(anyFn, undefined, like));
const typed: string = Reflect.apply((n: number, s: string) => s.repeat(n), undefined, [2, "ab"]);
console.log(typed.length);
const { apply } = Reflect;
console.log(apply((n: number) => n + 1, undefined, [1]));

// Objects made.
const made = Reflect.construct(Point, [3, 4]);
console.log(made.x + made.y, made instanceof Point, made);
const anyClass: any = Point;
console.log((Reflect.construct(anyClass, [5, 6]) as Point).sum, Reflect.construct(Map<string, number>, [[["k", 1]]]).get("k"), Reflect.construct(Date, [0]).getTime());

// Properties read.
const o = { a: 1, b: "two" };
const one: number = Reflect.get(o, "a");
const key: string = "b";
console.log(one + 1, Reflect.get(o, key), Reflect.get(o, "none"), Reflect.get(point, "sum"), Reflect.get([7, 8], 1), Reflect.get({}, "a"), Reflect.get(new Map([["k", 1]]), "size"));
console.log(Reflect.has(o, "a"), Reflect.has(o, "c"), Reflect.has(point, "sum"), Reflect.has(point, "plus"), Reflect.has([1], 0));

// Written.
console.log(Reflect.set(o, "a", 5), o.a, Reflect.set(o, key, "three"), o.b);
const open: Record<string, any> = {};
console.log(Reflect.set(open, "k", [1]), open);
console.log(Reflect.set(point, "twice", 8), point.x, Reflect.set(point, "sum", 1), point.sum, Reflect.set(point, "tag", "t"), point.tag);
const half: any = { get only() { return 1; } };
console.log(Reflect.set(half, "only", 2), half.only);
const list = [1, 2];
console.log(Reflect.set(list, 0, 9), Reflect.set(list, 2, 3), list);

// Deleted and listed.
const dict: Record<string, number> = { x: 1, y: 2 };
console.log(Reflect.deleteProperty(dict, "x"), Reflect.deleteProperty(dict, "none"), dict);
const sym = Symbol("s");
const mixed: any = { z: 1, [sym]: 2, a: 3 };
console.log(Reflect.ownKeys(mixed), Reflect.get(mixed, sym), Reflect.has(mixed, sym), Reflect.ownKeys(dict), Reflect.ownKeys([1, 2]), Reflect.ownKeys(made));

// Described.
const described: any = {};
console.log(Reflect.defineProperty(described, "v", { value: 1 }), described.v, Object.keys(described), Reflect.ownKeys(described));
console.log(Reflect.defineProperty(described, "w", { get() { return this.v + 1; }, enumerable: true }), described.w);
console.log(Reflect.getOwnPropertyDescriptor(o, "a"), Reflect.getOwnPropertyDescriptor(o, "none"));
console.log(Reflect.getPrototypeOf(point) === Point.prototype, Reflect.getPrototypeOf({}) === Object.prototype);

// Fixed objects.
const frozen: any = Object.freeze({ f: 1 });
console.log(Reflect.set(frozen, "f", 2), Reflect.set(frozen, "g", 2), Reflect.deleteProperty(frozen, "f"), Reflect.deleteProperty(frozen, "g"), frozen);
const closed: any = { c: 1 };
console.log(Reflect.isExtensible(closed), Reflect.preventExtensions(closed), Reflect.isExtensible(closed));
console.log(Reflect.set(closed, "c", 2), Reflect.set(closed, "d", 2), Reflect.defineProperty(closed, "e", { value: 1 }), closed);

// No objects.
for (const f of [() => Reflect.get(1 as any, "a"), () => Reflect.ownKeys("s" as any), () => Reflect.has(null as any, "a"), () => Reflect.set(undefined as any, "a", 1), () => Reflect.getPrototypeOf(1 as any), () => Reflect.isExtensible("s" as any)]) {
  try { f(); console.log("none"); } catch (e) { console.log((e as Error).constructor.name); }
}
const has: (o: object, key: PropertyKey) => boolean = Reflect.has;
console.log(has({ q: 1 }, "q"), ["a", "b"].map((k) => Reflect.has({ a: 1 }, k)));
console.log(typeof Reflect, typeof Reflect.apply);
