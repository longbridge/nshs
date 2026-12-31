// The keys of a class that are strings: not those of its symbols.
class Bag {
  size = 2;
  label = "bag";
  *[Symbol.iterator](): Generator<number> {
    yield this.size;
  }
  get [Symbol.toStringTag](): string {
    return "Bag";
  }
}

type Named<T> = { [K in Extract<keyof T, string>]: string };
type Titles = Record<keyof Bag & string, number>;

const names: Named<Bag> = { size: "the size", label: "the label" };
const titles: Titles = { size: 1, label: 2 };
console.log(names, titles, [...new Bag()], String(new Bag()));
