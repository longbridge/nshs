// nsh-core/nshs#47
type Kind = "card" | "currency";
const KINDS: Kind[] = ["card", "currency"];

const byKind: Map<Kind, { kind: Kind }> = new Map(KINDS.map((kind) => [kind, { kind }]));
console.log(byKind.get("card")?.kind);

const kindOf = new Map(KINDS.map((kind) => [kind + "s", kind]));
const k: Kind | undefined = kindOf.get("cards");
console.log(k);

const days = (h: { day: string; rate: number }[]): Map<string, number> => new Map(h.map((x) => [x.day, x.rate]));
console.log(days([{ day: "mon", rate: 2 }]).get("mon"));

const picked: Record<string, "yes" | "no"> = Object.fromEntries(KINDS.map((kind) => [kind, "yes" as "yes" | "no"]));
console.log(picked["card"]);

interface Link {
  realm: string;
}
const links: [string, Link][] = [["a", { realm: "x" }], ["b", { realm: "y" }]];
const moved: Record<string, Link> = Object.fromEntries(links.flatMap(([at, link]) => (at === "a" ? [["z", link]] : [])));
console.log(JSON.stringify(moved));
export {};

const widened = new Map(KINDS.map((kind) => [kind, "on"]));
widened.set("card", "off");
console.log(widened.get("card"), widened.get("currency"));
const rows = new Map([1, 2, 3].flatMap((n) => (n > 1 ? [[`k${n}`, n]] : [])) as [string, number][]);
console.log(rows.size, rows.get("k3"));
