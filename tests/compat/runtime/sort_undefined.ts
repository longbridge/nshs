// Undefined sorts after every string, including "undefined" and "z".
const names: (string | undefined)[] = ["z", undefined, "a", "undefined", undefined];
console.log(names.toSorted().join("|"), names.join("|"));
console.log(names.sort() === names, names.join("|"));

const scores: (number | undefined)[] = [undefined, 3, undefined, 1];
console.log(scores.sort((a, b) => (a ?? 0) - (b ?? 0)).join());

// Null still reaches the comparator. Equal keys retain their original order.
type Row = { rank: number; id: string } | null | undefined;
const rows: Row[] = [undefined, { rank: 2, id: "a" }, null, { rank: 1, id: "b" }, undefined, { rank: 2, id: "c" }];
function compare(a: Row, b: Row): number {
  if (a === undefined || b === undefined) throw new Error("compared undefined");
  return (a === null ? 0 : a.rank) - (b === null ? 0 : b.rank);
}
const show = (xs: Row[]) => xs.map((x) => x === undefined ? "-" : x === null ? "null" : x.id).join();
console.log(show(rows.toSorted(compare)), show(rows));
console.log(show(rows.sort(compare)));
const emptyRows: Row[] = [undefined, undefined];
console.log(show(emptyRows.sort(compare)));
