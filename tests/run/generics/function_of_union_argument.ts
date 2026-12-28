function each<T>(list: () => readonly T[], render: (item: () => T) => string, key?: ((item: T, index: number) => unknown) | "index"): string {
  return list().map((x, i) => render(() => x) + ":" + String(typeof key === "function" ? key(x, i) : key)).join();
}
const xs = [{ id: 1, n: "a" }, { id: 2, n: "b" }];
console.log(each(() => xs, (x) => x().n, (h) => h.id));
console.log(each(() => xs, (x) => x().n, "index"));
console.log(each(() => xs, (x) => x().n));
