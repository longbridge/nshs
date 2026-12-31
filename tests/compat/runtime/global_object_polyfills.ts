// What fills in globals leaves those that are there.
export {};
const g: any = globalThis;
g.Map ??= class {};
(globalThis as any).Set ||= class {};
globalThis.structuredClone ??= ((x: any): any => JSON.parse(JSON.stringify(x))) as typeof structuredClone;
if (!(globalThis as any).Promise) {
  (globalThis as any).Promise = {};
}
if (typeof globalThis.parseInt !== "function") {
  (globalThis as any).parseInt = (s: string) => s.length;
}
const from = { a: [1] };
const copy = structuredClone(from);
console.log(new Map([[1, 2]]).size, new Set([1, 1]).size, copy.a !== from.a, parseInt("12"));
(globalThis as any).filled ??= () => "mine";
(globalThis as any).filled ??= () => "later";
console.log(g.filled(), (globalThis as any).filled());
Promise.resolve(3).then((x) => console.log(x));
