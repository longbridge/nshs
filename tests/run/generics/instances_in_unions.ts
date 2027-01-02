// Objects of other instances of a generic class, used through a union of it
// and its subclass. (No other class has these fields: the classes that do agree
// on where they are, which says nothing of the other instances.)
class Cell<T> {
  n = 1;
  constructor(
    public v: T,
    public tag: string,
  ) {}
}
class Deep<T> extends Cell<T> {
  extra = 3;
}
class Small extends Cell<boolean> {
  more = "m";
}

const all: Cell<any>[] = [
  new Cell<number[]>([1], "a"),
  new Cell<boolean>(false, "b"),
  new Deep<string>("two", "c"),
  new Deep<boolean>(true, "d"),
  new Small(true, "e"),
  new Cell<number>(4, "f"),
];

function tested(c: Cell<any>): string {
  const k = c instanceof Deep ? 1 : 2;
  return `${k} ${c.tag} ${c?.tag} ${c.v} ${typeof c.v} ${c.n}`;
}
function declared(c: Cell<any> | Deep<any>): string {
  const { tag, v } = c;
  return tag + String(v) + { ...c }.tag;
}
function written(c: Cell<any>): string {
  const k = c instanceof Deep ? 1 : 2;
  c.tag += k;
  c.n++;
  c.v = c.v;
  return c.tag + c.n + String(c.v);
}

for (const c of all) console.log(tested(c), declared(c));
for (const c of all) console.log(written(c));
