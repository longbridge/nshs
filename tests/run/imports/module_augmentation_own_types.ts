// `declare module "…"` in a module adds to the interfaces of another, with
// types of its own module, as in tsc.
import { mk, type Base, type Box } from "./modules/augmented_lib";

type Tag = "a" | "b";
class Note {
  constructor(public s: string) {}
  hi() {
    return "hi " + this.s;
  }
}
interface HasNote {
  note?: Note;
}

declare module "./modules/augmented_lib" {
  interface Box<T> {
    tag?: Tag;
    more?: Record<string, Note>;
    none?: Record<never, never>;
    get?: (n: Note) => T;
  }
  interface Base extends HasNote {
    list?: Array<Note>;
  }
}

const b: Box<number> = mk(3);
b.tag = "a";
b.more = { x: new Note("q") };
b.none = {};
b.get = (n) => n.s.length;
console.log(JSON.stringify(b), b.more.x.hi(), b.get(new Note("four")));
const c: Base = { id: 1, note: new Note("z"), list: [new Note("l")] };
console.log(c.note!.hi(), c.list!.map((n) => n.hi()).join());
