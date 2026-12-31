// More instances of generic classes used as each other than are told apart
// one by one: by the class they all extend, and the own one first.

abstract class Source {
  reads = 0;
  abstract name(): string;
}

class Feed<T> extends Source {
  constructor(public value: T) {
    super();
  }
  name(): string {
    return `feed of ${typeof this.value}`;
  }
  read(): T {
    this.reads++;
    return this.value;
  }
}

class Other extends Source {
  name(): string {
    return "other";
  }
}

class Loud<T> extends Feed<T> {
  read(): T {
    console.log("loud");
    return super.read();
  }
}

type Any = string | number | boolean | bigint | null | string[] | Date;

const feeds: Feed<Any>[] = [
  new Feed("a"),
  new Feed(1),
  new Feed(true),
  new Feed(2n),
  new Feed(null),
  new Feed(["x", "y"]),
  new Feed(new Date(0)),
  new Feed<Any>("any"),
  new Loud(3),
];
for (const f of feeds) {
  const v = f.read();
  console.log(f.name(), v instanceof Date ? v.toISOString() : v, f.reads);
}

function what(x: unknown): string {
  if (x instanceof Feed) {
    return x.name();
  }
  if (x instanceof Promise) {
    return "promise";
  }
  return x instanceof Source ? `source ${x.name()}` : typeof x;
}
for (const x of [...feeds, new Other(), Promise.resolve(1), Promise.resolve("s"), {}, null, "s"]) {
  console.log(what(x));
}

async function settle(x: Any | Promise<Any>): Promise<string> {
  const later = x instanceof Promise;
  const v = await x;
  return `${later} ${v instanceof Date ? v.getTime() : v}`;
}

function* count<T>(items: T[]): Generator<T, number> {
  for (const i of items) {
    yield i;
  }
  return items.length;
}
const counts: Generator<Any, number>[] = [
  count(["a", "b"]),
  count([1]),
  count([true]),
  count([3n]),
  count([null]),
  count([["z"]]),
  count<Any>([1, "b"]),
];
for (const c of counts) {
  for (let r = c.next(); ; r = c.next()) {
    console.log(r.value, r.done);
    if (r.done) {
      break;
    }
  }
}

async function main(): Promise<void> {
  const all: (Any | Promise<Any>)[] = [
    Promise.resolve("p"),
    Promise.resolve(1),
    Promise.resolve(true),
    Promise.resolve(2n),
    Promise.resolve(null),
    Promise.resolve(["q"]),
    Promise.resolve(new Date(5)),
    "plain",
    null,
  ];
  for (const x of all) {
    console.log(await settle(x));
  }
  const some: unknown = Promise.resolve([1, 2]);
  const p = some as Promise<number[]>;
  console.log((await p).length);
  const none: unknown = undefined;
  console.log(none as Promise<string> | undefined);
}
main();
