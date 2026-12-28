function sum(v: unknown): number { if (Array.isArray(v)) { let n = 0; for (const x of v) n += sum(x); return n; } return typeof v === "number" ? v : 0; }
function first(o: object): unknown { return Array.isArray(o) ? o[0] : null; }
function len(v: unknown): number { if (!Array.isArray(v)) return -1; const [a, ...rest] = v; const xs: unknown[] = v; return v.length + rest.length + xs.length + (a === undefined ? 0 : 1); }
console.log(sum([1, [2, 3], [[4]]]), first([5]), len([1, 2]), len("x"), sum(new Float64Array(2)));
function show(value: unknown): string {
  if (value instanceof Uint8Array) return `[${Array.from(value).join(",")}]`;
  if (Array.isArray(value)) return `[${value.map(show).join(",")}]`;
  return String(value);
}
console.log(show([1, "a", [true, null]]), show(new Uint8Array([1, 2])), show(undefined));
function aa(value: unknown): string { if (Array.isArray(value)) return value.map((x) => String(x)).join(); return "n"; }
function bb(value: unknown): string { if (value instanceof Uint8Array) return "u"; if (Array.isArray(value)) return value.map((x) => String(x)).join(); return "n"; }
function cc(value: unknown): string { if (Array.isArray(value)) return value.map(cc).join(); return "n" + value; }
console.log(aa([1, 2]), bb([3]), cc([1, [2]]));
