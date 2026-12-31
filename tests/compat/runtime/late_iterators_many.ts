// Iterators of many kinds of classes, visited as `any`.
class A { [Symbol.iterator]() { let i = 0; return { next: () => ({ value: i++, done: i > 3 }) }; } }
class B { *[Symbol.iterator]() { yield "a"; yield "b"; } }
class C { [Symbol.iterator](): Iterator<number> { let i = 0; return { next(): IteratorResult<number> { return i < 2 ? { value: i++, done: false } : { value: undefined, done: true }; }, return(v?: any) { console.log("closed"); return { value: v, done: true }; } }; } }
class D { [Symbol.iterator]() { return new Map([["x", 1]])[Symbol.iterator](); } }
class E1 { [Symbol.iterator]() { return new Set([[1, 2]]).values(); } }
class F1 { [Symbol.iterator]() { return "hi"[Symbol.iterator](); } }
const list: any[] = [new A(), new B(), new C(), new D(), new E1(), new F1()];
for (const x of list) { const out: any[] = []; for (const y of x) out.push(y); console.log(out, [...x]); }
const [p, q] = list[1]; console.log(p, q);
function g(...xs: any[]) { return xs.length; }
console.log(g(...list[1], ...list[0]));
console.log(new Set(list[5]).size, new Map(list[3]).get("x"), Object.fromEntries(new D()));
console.log(Array.from(list[4]), Math.max(...(list[0] as Iterable<number>)));
