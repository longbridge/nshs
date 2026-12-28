interface Sel { row?: number; column?: string }
let selected: Sel | null = null;
function set(s: Sel | null) { selected = s; }
function row(): string {
  if (true && selected?.row !== undefined && selected.column === undefined) { const row = selected.row; return "row " + (row + 1); }
  return "none";
}
console.log(row()); set({ row: 4 }); console.log(row()); set({ row: 1, column: "c" }); console.log(row());
interface In { v?: number; s?: string | number; kind: "a" | "b" }
interface Out { inner: In | null; n: number }
const mk = (i: In | null): Out => ({ inner: i, n: 9 });
function f(o: Out | undefined, want: number): string {
  const out: string[] = [];
  if (o?.inner?.v !== undefined) out.push("v" + (o.inner.v + o.n));
  if (o?.inner?.v != null) out.push("nn" + o.inner.v.toFixed(1));
  if (o?.inner?.v === want) out.push("w" + o.inner.kind);
  if (o?.inner?.v === undefined) { out.push("no v"); } else { out.push("yes" + o.inner.v); }
  if (typeof o?.inner?.s === "string") out.push(o.inner.s.toUpperCase());
  if (typeof o?.inner?.s !== "undefined") out.push("s" + o.inner.s);
  if (o?.inner === null) out.push("null" + o.n);
  if (o?.inner?.kind === "a") out.push("a" + o.inner.kind + o.n);
  if (o?.inner?.kind !== "b") out.push("not b"); else out.push("b" + o.inner.kind);
  if (!(o?.n !== undefined)) return out.join() + "|gone";
  return out.join() + "|" + o.n;
}
console.log(f(undefined, 1)); console.log(f(mk(null), 1));
console.log(f(mk({ v: 1, s: "x", kind: "a" }), 1)); console.log(f(mk({ v: 2, s: 5, kind: "b" }), 1));
