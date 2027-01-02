type Kind = "card" | "currency";
const kinds: Kind[] = ["card", "currency"];
const byName = new Map(kinds.map((kind) => [kind + "s", kind]));
byName.set("cards", "other");

function first<V>(entries: [string, V][]): V { return entries[0][1]; }
const wrong: string = first(kinds.flatMap((kind) => kind === "card" ? [[kind, 1]] : []));

const ordinary = kinds.map((kind) => [kind, kind.length]);
const notATuple: number = ordinary[0][1];
