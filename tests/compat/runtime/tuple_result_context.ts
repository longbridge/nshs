type Kind = "card" | "currency";
const kinds: Kind[] = ["card", "currency"];

const byKind: Map<Kind, { kind: Kind }> = new Map(kinds.map((kind) => [kind, { kind }]));
console.log(byKind.get("card")?.kind);
const kindOf = new Map(kinds.map((kind) => [kind + "s", kind]));
const k: Kind | undefined = kindOf.get("cards");
console.log(k);

const days = (h: { day: string; rate: number }[]): Map<string, number> =>
  new Map(h.map((x) => [x.day, x.rate]));
console.log(days([{ day: "mon", rate: 2 }]).get("mon"));
const picked: Record<string, "yes" | "no"> = Object.fromEntries(
  kinds.map((kind) => [kind, "yes" as "yes" | "no"]),
);
console.log(picked["card"]);

interface Link { realm: string }
const links: [string, Link][] = [["a", { realm: "x" }], ["b", { realm: "y" }]];
const moved: Record<string, Link> = Object.fromEntries(
  links.flatMap(([at, link]) => (at === "a" ? [["z", link]] : [])),
);
console.log(JSON.stringify(moved));

// A row producer and consumer with the same signatures in user code.
function rows<T>(make: () => readonly T[]): T[] { return [...make()]; }
function first<V>(pairs: [string, V][]): V { return pairs[0][1]; }
const value: Kind = first(rows(() => kinds.length === 0 ? [] : [["x", kinds[0]], ["y", kinds[1]]]));
console.log(value);

// The receiver's callback does not consume the outer tuple context.
const sized = new Map(kinds.map((kind) => [kind, kind.length]).map((parts) => [parts.join(), parts.length]));
const count: number | undefined = sized.get("card,4");
console.log(count);

// Fresh literals still widen, and unrelated arrays stay mutable.
const flags = new Map(kinds.map((kind) => [kind, "yes"]));
flags.set("card", "no");
console.log(flags.get("card"));
const ordinary = kinds.map((kind) => [kind + "s", kind]);
ordinary[0][1] = "another";
console.log(ordinary[0].join());
