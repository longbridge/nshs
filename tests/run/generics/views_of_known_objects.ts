// Objects of an instance of a generic class that others are used as too: what
// is done to one whose class is known where it is used, and to one that is
// not, or that is missing.

class Cell<T> {
  writes = 0;
  constructor(public value: T) {}
  get(): T {
    return this.value;
  }
  set(value: T): this {
    this.value = value;
    this.writes++;
    return this;
  }
  get twice(): [T, T] {
    return [this.value, this.value];
  }
}

class Loud<T> extends Cell<T> {
  get(): T {
    console.log("loud");
    return super.get();
  }
}

type Any = string | number | boolean | null | string[] | Date;

// Uses each instance as one of another.
const cells: Cell<Any>[] = [
  new Cell("a"),
  new Cell(1),
  new Cell(true),
  new Cell(null),
  new Cell(["x"]),
  new Cell(new Date(0)),
  new Loud(2),
];
for (const c of cells) {
  const v = c.get();
  console.log(v instanceof Date ? v.getTime() : v, c.twice.length, c.writes);
}
const wide: Cell<number | string> = new Cell<number>(4);
wide.set(5);
console.log(wide.get(), wide.writes);

function make(n: number): Cell<number> {
  return new Cell(n);
}

// Always of the one class.
function known(): number {
  const c = make(1);
  let sum = 0;
  for (let i = 0; i < 1000; i++) {
    c.set(c.get() + 1);
    c.value += 1;
    sum += c.value + c.twice[0];
  }
  return sum + c.writes;
}
console.log(known());

// Of one of two.
function either(loud: boolean): number {
  const c: Cell<number> = loud ? new Loud(7) : make(8);
  c.value++;
  return c.get() + c.set(3).value;
}
console.log(either(false), either(true));

// Missing: what is thrown names the member.
function missing(at: number): Cell<number> {
  const list = [make(1)];
  return list[at];
}
const uses: ((c: Cell<number>) => unknown)[] = [
  (c) => c.get(),
  (c) => c.value,
  (c) => (c.value = 1),
  (c) => c.twice,
  (c) => c.set(1),
];
for (const use of uses) {
  try {
    console.log(typeof use(missing(0)));
    use(missing(1));
  } catch (e) {
    console.log((e as Error).name, (e as Error).message);
  }
}

// Generators of many types, in one another and left early.
function* numbers(n: number): Generator<number> {
  try {
    for (let i = 0; i < n; i++) yield i;
  } finally {
    console.log("done", n);
  }
}
function* words(): Generator<string> {
  yield* ["a", "b"];
}
function* pairs(): Generator<[string, number]> {
  for (const w of words()) for (const n of numbers(2)) yield [w, n];
}
function* mixed(): Generator<Any> {
  yield* words();
  yield* numbers(1);
  yield null;
}
let total = 0;
for (const n of numbers(10)) {
  if (n > 5) break;
  total += n;
}
for (const [w, n] of pairs()) total += w.length + n;
console.log(total, [...mixed()]);
const all: Iterable<Any>[] = [numbers(2), words(), mixed(), new Set([true])];
for (const each of all) console.log([...each].length);
try {
  for (const n of numbers(3)) {
    if (n === 1) throw new Error(`at ${n}`);
  }
} catch (e) {
  console.log((e as Error).message);
}
