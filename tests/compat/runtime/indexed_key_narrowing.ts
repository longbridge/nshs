const totals: { life?: number; shield?: number } = { life: 4 };
const show = (n: number): string => n.toFixed(1);
for (const key of ["life", "shield"] as const) {
  if (totals[key] !== undefined) console.log(key, show(totals[key]));
}

interface Options {
  duration?: number;
  maxDuration?: number;
  enabled: boolean;
  [name: string]: number | boolean | undefined;
}
function send(options: Options, key: "duration" | "maxDuration"): string {
  if (options[key] === undefined) return "missing";
  options.enabled = true;
  return show(options[key]);
}
console.log(send({ enabled: false, maxDuration: 0 }, "maxDuration"));
console.log(send({ enabled: true }, "duration"));

function read(key: 0 | 1) {
  const pair: { 0?: number; 1?: number } = { 1: 8 };
  return () => pair[key] == null ? "-" : show(pair[key]);
}
console.log(read(0)(), read(1)());

const mixed: { count?: number; label?: string } = { count: 2, label: "ready" };
for (const key of ["count", "label"] as const) {
  if (typeof mixed[key] === "number") console.log(show(mixed[key]));
  else if (mixed[key] !== undefined) console.log(mixed[key].toUpperCase());
}

interface Item { name: string }
const reg: Record<string, Item | undefined> = { a: { name: "x" } };
const stats = { hits: 0 };
function label(id: string): string {
  if (reg[id] === undefined) return "-";
  stats.hits = stats.hits + 1;
  return reg[id].name;
}
console.log(label("a"), label("b"), stats.hits);

class Holder {
  busy = false;
  firstLen(xs: (string | null)[], i: number): number {
    if (xs[i] === null) return 0;
    this.busy = true;
    return xs[i].length;
  }
}
const holder = new Holder();
console.log(holder.firstLen(["hi", null], 0), holder.firstLen(["hi", null], 1), holder.busy);

const st = { n: 0 };
function countLabel(id: string): string {
  if (reg[id] === undefined) return "-";
  st.n++;
  return reg[id].name;
}
console.log(countLabel("a"), st.n);

function byName(obj: { a?: number; [k: string]: number | undefined }, key: string): number {
  if (obj[key] !== undefined) {
    obj.a = undefined;
    return obj[key];
  }
  return -1;
}
console.log(byName({ a: 1, b: 2 }, "b"), byName({ a: 1 }, "c"));

function guarded(k: "a" | "b" | "all"): string {
  if (reg[k] === undefined || k === "all") return "-";
  if (k === "a") return reg[k].name.toUpperCase();
  return reg[k].name;
}
console.log(guarded("a"), guarded("b"), guarded("all"));

function collect(keys: string[], other: string): string {
  const seen: Record<string, number> = {};
  const cache: any = {};
  let names = "";
  for (const k of keys) {
    if (!reg[k]) continue;
    seen[k] = (seen[k] ?? 0) + 1;
    cache[k] = seen[k];
    delete seen["old" + k];
    delete cache[k];
    reg[other] = { name: "y" };
    names += reg[k].name;
  }
  return names + seen.a;
}
console.log(collect(["a", "b", "a"], "b"));

function throughAliases(obj: { a?: number; b?: number }, key: "a" | "b"): string {
  const alias: any = obj;
  const dict: Record<string, number | undefined> = obj;
  if (obj[key] === undefined) return "-";
  alias.a = undefined;
  delete dict.a;
  return show(obj[key]);
}
console.log(throughAliases({ a: 1, b: 2 }, "b"));

function numeric(o: { a: number; b?: string }, k: "a" | "b"): number {
  return o[k] !== undefined && k === "a" ? o[k] : 0;
}
function tuple(a: [number | undefined, string], i: 0 | 1): number {
  return i === 0 && a[i] !== undefined ? a[i] : 0;
}
console.log(numeric({ a: 7 }, "a"), tuple([8, "x"], 0), tuple([undefined, "x"], 0));

function twice(d: Record<string, number | string | undefined>, k: string): number {
  if (d[k] !== undefined && k === "a" && typeof d[k] === "number") return d[k];
  return 0;
}
function literal(o: { a: "x"; b?: string }, k: "a" | "b"): "x" {
  if (typeof o[k] === "string" && k === "a") return o[k];
  return "x";
}
console.log(twice({ a: 7 }, "a"), twice({ a: "x" }, "a"), literal({ a: "x" }, "a"));
