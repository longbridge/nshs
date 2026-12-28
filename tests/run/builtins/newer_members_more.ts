export {};
console.log("ab".match("a"), [..."abab".matchAll(/a/g)].length, "ab".search("b"));
console.log(Number(), JSON.stringify(String()), Boolean(), Object.values({ a: 1 }), new Date(0).valueOf());
console.log(Object.assign({ a: 1 }, { b: 2 }, { c: 3 }, { d: 4 }));
console.log(Object.fromEntries(new Map([["a", 1]])), Object.fromEntries([["x", 1] as [string, number]].values()));
class P { #p = 1; static has(o: object) { return #p in o; } get() { return this.#p; } }
console.log(P.has(new P()), P.has({}));
const e: unknown = new TypeError("x"); console.log(Object.prototype.toString.call([]), e instanceof Error);
Promise.try(() => 5).then((v) => console.log("try", v));
Promise.any([Promise.reject(new Error("a")), Promise.resolve(2)]).then((v) => console.log("any", v));
console.log((5n).toLocaleString(), (1234.5).toLocaleString(), new Uint8Array([1, 2]).toLocaleString());
enum Q { A }
console.log(Q[0], Math.f16round(1.1), (12345n).valueOf());
