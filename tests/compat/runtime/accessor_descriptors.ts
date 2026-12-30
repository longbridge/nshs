// What `Object.getOwnPropertyDescriptor` tells of getters and setters.
let ran = 0;
const literal: any = {
  get both() {
    ran++;
    return 1;
  },
  set both(v: number) {
    console.log("set", v);
  },
  get only() {
    ran++;
    return "only";
  },
  plain: 2,
};

function told(o: any, key: string): string {
  const d = Object.getOwnPropertyDescriptor(o, key);
  if (d === undefined) return "none";
  return `${typeof d.get} ${typeof d.set} ${"value" in d} ${d.enumerable} ${d.configurable}`;
}

console.log(told(literal, "both"));
console.log(told(literal, "only"));
console.log(told(literal, "plain"));
console.log(told(literal, "missing"));
// Asking runs no getter.
console.log(ran);
const both = Object.getOwnPropertyDescriptor(literal, "both")!;
console.log(both.get!());
both.set!(5);

const defined: any = {};
const get = (): number => 7;
Object.defineProperty(defined, "x", { get, enumerable: true, configurable: true });
console.log(told(defined, "x"));
console.log(Object.getOwnPropertyDescriptor(defined, "x")!.get === get);

// A copy of all of them keeps them.
const copy: any = Object.defineProperties({}, Object.getOwnPropertyDescriptors(literal));
const before = ran;
console.log(copy.only, copy.plain, ran - before);

class Point {
  x = 1;
  get double(): number {
    return this.x * 2;
  }
}
// A class's accessor is the prototype's, no own property.
console.log(told(new Point(), "double"), told(new Point(), "x"));

// An optional property of type `any` that an object is without.
interface Some {
  a?: any;
  b?: string;
}
function made(first: boolean): Some {
  return first ? { a: 1 } : { b: "b" };
}
const first = made(true);
const second = made(false);
console.log("a" in first, "b" in first, "a" in second, "b" in second);
