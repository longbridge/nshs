// `||` of an absent value and a function that may give `null`.
type Item = { path: string };
const other = (): Item | null => ({ path: "b" });
const pathOf = (v: Item | null): string => (v ? v.path : "none");
const items: Item[] = []; console.log(pathOf(items[0] || other()));
const rec: Record<string, Item> = {}; console.log(pathOf(rec["k"] || other()), pathOf(rec["k"] && other()));
