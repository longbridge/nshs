// `Array.isArray` of an absent entry.
const rows: Record<string, string[]> = { x: ["1"] };
console.log(rows["y"] === undefined, Array.isArray(rows["y"]), Array.isArray(rows["x"]));

// Of a type that is always an array, so that the other branch has none left.
function firstOf(x: number[]): number {
  return Array.isArray(x) ? x[0] : x;
}
type ElementOf<T> = T extends (infer U)[] ? U : T;
const first = <T,>(x: T): ElementOf<T> => (Array.isArray(x) ? x[0] : x) as ElementOf<T>;
console.log(firstOf([1]), firstOf(({} as { a: number[] }).a), first([2]), first("s"));
