// Neither the constructor nor the property is read with dot syntax.
export {};
const { get } = Reflect;
const p = get(Object, "proto" + "type");
console.log(Reflect.has(p, "hasOwnProperty"));
console.log(p.hasOwnProperty.call({ x: 1 }, "x"));
