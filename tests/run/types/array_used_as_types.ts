// An array of `any` used as one of a type keeps that type: what is written to
// it later, by whoever has it, is checked.
const attempt = (name: string, f: () => unknown) => {
  try {
    console.log(name, f());
  } catch (e) {
    console.log(name, (e as Error).name, (e as Error).message);
  }
};
class Dog {
  constructor(public name: string) {}
}
class Cat {
  lives = 9;
}
interface P {
  a: number;
}
interface Q {
  b: string;
}

const zs: any[] = [];
const strings = zs as string[];
zs.push("a");
attempt("push", () => zs.push(5));
attempt("push object", () => zs.push({ a: 1 }));
attempt("set", () => (zs[0] = {}));
attempt("grow", () => (zs[3] = 1));
attempt("splice", () => zs.splice(0, 0, 7 as any));
attempt("unshift", () => zs.unshift(7));
attempt("fill", () => zs.fill(7));
console.log(strings.map((s) => s.toUpperCase()), zs === strings);

// Of one of several types.
const us: (string | Dog)[] = [];
const dogs = us as unknown as any as Dog[];
us.push(new Dog("rex"));
attempt("union", () => us.push("a"));
console.log(dogs.map((d) => d.name));

// An empty array that several places use as arrays of their own type.
const EMPTY: any[] = [];
const names = (): string[] => EMPTY;
const pets = (): Dog[] => EMPTY;
const sizes = (): number[] => EMPTY;
const flags = (): boolean[] => EMPTY;
console.log(names().length, pets().length, sizes().length, flags().join(), names() === EMPTY);
console.log((sizes() as unknown) === names(), sizes().map((x) => x + 1), pets() as unknown === EMPTY);
attempt("sizes", () => sizes().push(1));
attempt("sizes set", () => (sizes()[0] = 1));
attempt("sizes length", () => (sizes().length = 2));
attempt("names", () => names().push("a"));
attempt("pets", () => pets().push(new Dog("a")));
attempt("any", () => EMPTY.push(1));
console.log(EMPTY, [...sizes(), 1], [...names(), "a"], EMPTY.concat([1]), JSON.stringify(EMPTY));

// Used as two types that have values in common.
const both: any[] = [{ a: 1, b: "x" }];
const ps = both as P[];
const qs = both as Q[];
attempt("p", () => ps.push({ a: 2 }));
attempt("q", () => qs.push({ b: "y" }));
attempt("p and q", () => ps.push({ a: 3, b: "z" } as P));
console.log(both.length);

// A leaf class and strings.
const mixed: any[] = [];
const cats = mixed as Cat[];
const words = mixed as string[];
attempt("cat", () => cats.push(new Cat()));
attempt("word", () => words.push("a"));
console.log(mixed);

// Nested ones, and one of a union that does not fit is left as it was.
const table: any = [[], []];
const rows = table as string[][];
attempt("cell", () => table[0].push(1));
attempt("row", () => table.push([1]));
rows[0].push("x");
console.log(rows, table);
const inner: any[] = ["a"];
const odd: any = [inner, [1]];
attempt("odd", () => (odd as string[][]).length);
attempt("inner", () => inner.push(2));

// A wider type later does not loosen a narrower one.
const narrow: any = [new Dog("a")];
const d2 = narrow as Dog[];
const wide = narrow as unknown[];
const objects = narrow as object[];
attempt("wide", () => wide.push(1));
attempt("objects", () => objects.push({}));
objects.push(new Dog("b"));
console.log(d2.map((d) => d.name));

// Tuples.
const row: any[] = ["a", 1];
const [k, v] = row as [string, number];
row[1] = 2;
attempt("tuple", () => (row[1] = "b"));
console.log(k, v, row);

// Hot loops: the same in native code.
const add = (xs: Cat[], c: Cat) => xs.push(c);
let failed = 0;
const lots: any[] = [];
for (let i = 0; i < 5000; i++) {
  if (i === 4000) (lots as Cat[]).length;
  try {
    lots.push(i > 4500 && i % 2 ? "s" : new Cat());
  } catch {
    failed++;
  }
  add(lots as Cat[], new Cat());
}
console.log(failed, (lots as Cat[]).reduce((n, c) => n + c.lives, 0));
