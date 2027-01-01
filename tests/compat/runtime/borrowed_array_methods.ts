// The methods of `Array.prototype` called on what is like an array: the
// result is an array.

const view = new Uint8Array([7, 2, 40, 11]).subarray(1, 3);
const out = Reflect.apply(Array.prototype.slice, view, []);
console.log(Array.isArray(out), JSON.stringify(out));
console.log(JSON.stringify(Array.prototype.slice.call(view)), Array.isArray(Array.prototype.slice.call(view)));
console.log(JSON.stringify(Array.prototype.slice.call(view, 1)), JSON.stringify(Array.prototype.slice.apply(view, [0, 1])));
console.log(JSON.stringify(Array.prototype.map.call(view, (x: number) => x * 1000)));
console.log(JSON.stringify(Reflect.apply(Array.prototype.map, view, [(x: number) => x * 1000])));
console.log(Array.prototype.join.call(view, "-"), Array.prototype.indexOf.call(view, 40));
console.log(JSON.stringify(Array.prototype.concat.call([1], [2], 3)));
console.log(JSON.stringify(Array.prototype.filter.call("abcabc", (c: string) => c !== "b")));
console.log(JSON.stringify(Array.prototype.slice.call({ length: 2, 0: "a", 1: "b" })));
console.log(Array.prototype.concat.call(view, [1]).length, Reflect.apply(Array.prototype.concat, view, [[1], 2]).length);
const slice = Array.prototype.slice;
console.log(JSON.stringify(slice.call([1, 2, 3], 1)), JSON.stringify(slice.call(view)));
const unknown: any = new Float64Array([1.5, 2.5]);
console.log(JSON.stringify(Array.prototype.slice.call(unknown)), JSON.stringify(slice.apply(unknown, [1])));
const list = [3, 1, 2];
Reflect.apply(Array.prototype.push, list, [0]);
Reflect.apply(Array.prototype.sort, list, []);
console.log(list.join());
Reflect.apply(Array.prototype.fill, view, [5]);
console.log(view.join());
console.log(Reflect.apply(Uint8Array.prototype.slice, view, []) instanceof Uint8Array);
for (const on of [undefined, null]) {
  try {
    console.log(slice.call(on as unknown as number[]));
  } catch (e) {
    console.log((e as Error).name);
  }
}
