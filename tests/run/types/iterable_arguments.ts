// Array literals where an iterable is expected, object literals for a union
// of a dictionary and an iterable, and telling them apart by
// Symbol.iterator.
function pairs(it: Iterable<[string, string]>) {
  const r = [];
  for (const [a, b] of it) r.push(a + "=" + b);
  return r.join("&");
}
console.log(
  pairs([
    ["a", "1"],
    ["b", "2"],
  ]),
);
console.log(pairs(new Map([["m", "n"]])));
function q(init: Record<string, string> | Iterable<[string, string]>) {
  if (Symbol.iterator in init) return "it:" + pairs(init as Iterable<[string, string]>);
  const r = [];
  for (const k of Object.keys(init))
    r.push(k + ":" + (init as Record<string, string>)[k]);
  return r.join();
}
console.log(q({ a: "1", b: "2" }), q([["x", "y"]]), q(new Map([["m", "n"]])));
const obj = { k: "v" };
console.log(q(obj));
interface HI {
  readonly href: string;
  readonly params: PI;
}
interface PI {
  get(k: string): string | null;
}
class PImpl {
  get(k: string): string | null {
    return k === "a" ? "yes" : null;
  }
  extra = 1;
}
class H {
  readonly params: PImpl = new PImpl();
  constructor(readonly href: string) {}
}
const h: HI = new H("http");
console.log(h.href, h.params.get("a"), h.params.get("b"));
interface HM {
  params: PI;
}
const hm: HM = new H("x");
console.log(hm.params.get("a"));
const its: Iterable<number> = [1, 2];
console.log([...its]);
const itu: Iterable<string | number> = [1, "a"];
console.log(Array.from(itu));
