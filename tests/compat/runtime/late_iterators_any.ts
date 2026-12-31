// What iterates a class only known as `any`.
class H { list: [string, string][] = [["x", "y"]]; [Symbol.iterator](): IterableIterator<[string, string]> { return this.list[Symbol.iterator](); } }
const a: any = new H();
for (const x of a) console.log(x);
console.log([...a]);
console.log(new Map(a).size);
console.log(JSON.stringify(Object.fromEntries(new H())));
