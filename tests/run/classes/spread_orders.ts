// What objects made with spreads have, and in what order, for sources of the
// same type that have different properties: again and again, as it is
// remembered.
interface Item {
  id: number;
  name?: string;
  tags?: string[];
  price?: number | null;
}
function make(i: number): Item {
  switch (i % 8) {
    case 0:
      return { id: i };
    case 1:
      return { price: null, id: i };
    case 2:
      return { name: "n", id: i, tags: undefined };
    case 3: {
      const x: Item = { id: i };
      x.tags = ["t"];
      x.name = "late";
      return x;
    }
    case 4: {
      const x: Item = { name: "gone", id: i, price: 1 };
      delete x.name;
      return x;
    }
    case 5: {
      const x: Item = { name: "gone", id: i, price: 2 };
      delete x.name;
      x.name = "back";
      return x;
    }
    case 6:
      return { tags: [], price: undefined, name: undefined, id: i };
    default:
      return { ...{ price: 7 }, id: i, ...(i % 16 === 7 ? { name: "odd" } : {}) };
  }
}
const seen = new Map<string, number>();
function note(kind: string, x: object): void {
  const text = `${kind} ${Object.keys(x).join()} ${JSON.stringify(x)}`.replace(/"id":\d+/, '"id":_');
  seen.set(text, (seen.get(text) ?? 0) + 1);
}
interface More extends Item {
  extra?: boolean;
  at: number;
}
class Point {
  #hidden = 1;
  x = 1;
  y?: number;
  get sum(): number {
    return this.x + this.#hidden;
  }
}
for (let i = 0; i < 160; i++) {
  const x = make(i);
  note("copy", { ...x });
  note("before", { name: "first", ...x });
  note("after", { ...x, name: "last" });
  note("both", { at: 1, ...x, extra: true } satisfies More);
  const more: More = { ...x, at: 2 };
  note("more", more);
  note("two", { ...x, ...make(i + 3) });
  note("three", { ...make(i + 1), id: 0, ...x, tags: ["z"] });
  note("maybe", { ...(i % 3 === 0 ? undefined : x), at: 3 });
  const { name, ...rest } = x;
  note("rest", rest);
  note("rest again", { ...rest, name });
  const p = new Point();
  if (i % 2) p.y = i % 4;
  note("class", { ...p, z: 1 });
  note("wider", { ...(x as object) });
  const any: any = x;
  note("any", { ...any, at: 4 });
}
for (const [text, n] of seen) console.log(n, text);
// Properties a type does not tell of, added later to objects alike.
const plain: { a: number; b?: number }[] = [{ a: 1 }, { a: 2 }];
Object.assign(plain[1], { c: 5 });
for (const x of plain) {
  const y = { ...x };
  y.b = 7;
  console.log(JSON.stringify(y), JSON.stringify({ b: 0, ...x }));
}
// A copy is changed on its own.
const from = make(3);
const copy = { ...from };
delete copy.tags;
copy.price = 4;
console.log(JSON.stringify(from), JSON.stringify(copy), JSON.stringify({ ...copy }));
