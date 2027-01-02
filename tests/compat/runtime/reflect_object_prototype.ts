// Object.prototype methods keep the supplied receiver when used as functions.
export {};
const proto = Object.prototype;
const own = proto.hasOwnProperty;
const tag = proto.toString;
const obj = { v: 42 };
const xs = [1, 2];
const present: boolean = Reflect.apply(own, obj, ["v"]);
const arrayTag: string = Reflect.apply(tag, xs, []);
console.log(present, Reflect.apply(own, obj, ["missing"]), arrayTag);
console.log(own.call(obj, "v"), own.apply(obj, ["v"]), tag.call(xs));
console.log(Object.prototype.toString.call(null), tag.apply(undefined, []), Reflect.apply(tag, null, []));

Object.defineProperty(obj, "hidden", { value: 1, enumerable: false });
console.log(Reflect.apply(own, obj, ["hidden"]), Reflect.apply(Object.prototype.propertyIsEnumerable, obj, ["hidden"]));
const enumerable = Object.prototype.propertyIsEnumerable;
console.log(enumerable.call(obj, "hidden"), enumerable.apply(obj, ["v"]));
const above = proto.isPrototypeOf;
const value = proto.valueOf;
console.log(Reflect.apply(above, proto, [obj]), Reflect.apply(value, obj, []) === obj);
console.log(above.call(proto, obj), above.apply(obj, [xs]), value.call(obj) === obj, value.apply(xs, []) === xs);
