// `&&`, `||` and conditions of values absent though their types have no
// `undefined`.
type Item = { path: string };
const items: Item[] = [{ path: "a" }], rec: Record<string, Item> = {};
const log: string[] = [];
const other = (): Item | undefined => { log.push("other"); return undefined; };
const show = (v: unknown) => console.log(v === undefined ? "undefined" : v === null ? "null" : JSON.stringify(v));
show(items[0] || other()); show(items[5] || other()); show(log);
const s: Item | string = items[3] || "text"; show(s);
const u: unknown = items[3] || 7; show(u);
const a: any = items[3] && 7; show(a);
const n: number | undefined = items[3] && 7; show(n);
const n2: number | undefined = items[0] && 7; show(n2);
let count = 0;
items[3] && count++; items[0] && (count += 10); items[3] || (count += 100); items[0] || (count += 1000);
rec.x && log.push("no"); rec.x || log.push("yes");
show(count); show(log);
const cb: () => void = () => items[3] && count++; cb(); show(count);
const b: boolean | undefined = items[3] && true; show(b);
const name: string | undefined = items[3] && items[3].path; show(name);
const str = (items[3] && "x") ?? "none"; show(str);
function pick(k: string): string { return (rec[k] || items[0]).path; } show(pick("q"));
const o: { a?: number } = {}; const p = count > 0 ? o : {}; show(p.a);
let arr: string[] = ["z"]; const rows: Record<string, string[]> = {};
show((rows.a || arr).length); show((rows.a || []).length); show([...(rows.a || arr)]);
const f: Record<string, (x: number) => number> = {}; show((f.a || ((x) => x + 1))(2));
export {};
