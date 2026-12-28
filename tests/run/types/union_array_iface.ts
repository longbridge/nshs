// Members an array type and an interface of a union both have, and `T`
// inferred from an instance through the interface's methods.
interface Rows<T> {
  readonly length: number;
  at(index: number): T;
  name?: string;
}
// (An optional property may be left out.)
class Lines implements Rows<string> {
  length: number;
  constructor(n: number) {
    this.length = n;
  }
  at(i: number): string {
    return "line " + i;
  }
}
function count(rows: readonly string[] | Rows<string>): number {
  return rows.length;
}
console.log(count(["a", "b"]), count(new Lines(7)));
function first<T>(rows: readonly T[] | Rows<T>): T | undefined {
  return rows.at(0);
}
console.log(first([3, 4]), first(new Lines(1)), first<string>(["q"]));
function draw<T>(p: { each: readonly T[] | Rows<T>; show: (x: T) => string }): string {
  return p.show(p.each.at(0)!);
}
console.log(draw({ each: new Lines(2), show: (x) => x.toUpperCase() }));
console.log(draw({ each: [1, 2], show: (x) => x.toFixed(1) }));
const r: Rows<string> = new Lines(3);
console.log(r.name);
