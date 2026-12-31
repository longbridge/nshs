// An optional tuple of a type no other value of the program has.
interface Labeled {
  id: number;
  at?: [number, string];
  all?: [string, number][];
}
class Point {
  constructor(public id: number) {}
}
const p = new Point(1);
Object.assign(p, { at: [1, "t"], all: [["a", 1], ["b", 2]] });
const show = (x: Labeled) => console.log(x.id, x.at?.[0], x.at?.[1], x.all?.map(([k, v]) => k + v));
show(p as Labeled);
show(new Point(2) as Labeled);
