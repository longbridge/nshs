// nsh-core/nshs#48
type Section = "market" | "stash";
const visited: ReadonlySet<Section> = new Set(["market"]);
console.log(visited.has("market"), visited.has("stash"));
const size = (s: Set<Section>): number => s.size;
console.log(size(new Set(["market", "stash"])));
export {};

const either: Set<string | number> = new Set(["a"]);
either.add(1);
console.log(either.size, [...either].join());
const kinds: Map<Section, Section | null> = new Map([["market", "stash"], ["stash", null]]);
console.log(kinds.get("market"), kinds.get("stash"));
class Box<T> {
  constructor(public value: T) {}
}
const box: Box<Section> = new Box("market");
box.value = "stash";
console.log(box.value);
const loose = new Set(["x"]);
loose.add("y");
const source = [1, 2];
const mixedSet: Set<number | string> = new Set(source);
mixedSet.add("p");
console.log(loose.size, [...mixedSet].map((x) => typeof x).join());
const optional: Map<string, number | undefined> = new Map([["a", 1]]);
optional.set("b", undefined);
console.log(optional.size, optional.get("b"));
