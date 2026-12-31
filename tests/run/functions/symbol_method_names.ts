// The `name` of methods whose keys are symbols.
class A { *[Symbol.iterator]() { yield 1; } get [Symbol.toStringTag]() { return "A"; } static [Symbol.hasInstance](x: any) { return false; } }
const o = { [Symbol.iterator]() { return [1][Symbol.iterator](); } };
console.log(A.prototype[Symbol.iterator].name, o[Symbol.iterator].name, new A()[Symbol.iterator].name);

const own = Symbol("mine"), none = Symbol(), reg = Symbol.for("app.x");
class B { [own]() {} [none]() {} [reg]() {} static [own]() {} }
const b = new B(); console.log([b[own].name, b[none].name, b[reg].name, B[own].name]);
const any: any = new B(); console.log(any[own].name, any[own].length, any[own]);
