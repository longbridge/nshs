// Spreads that have undefined, properties deleted by key.

// Spread undefined.
{
  const a = { x: 1, y: 2 }; const b: { y?: number } = { y: undefined }; const c = { ...a, ...b }; console.log(c.y, "y" in c, c); const d: { y?: number } = {}; console.log({ ...a, ...d }); console.log({ ...a, ...{ y: 5 } });
}

// Spread options.
{
  interface O { size?: number; color?: string; on?: () => number; tags?: string[] } const dflt = { size: 10, color: "red", on: () => 1, tags: ["a"] }; function mk(o: O = {}) { const r = { ...dflt, ...o }; return [r.size, r.color, r.on?.(), r.tags]; } console.log(mk(), mk({ size: 1 }), mk({ color: undefined, on: undefined }), mk({ size: undefined, tags: undefined }));
}

// Spread nullable.
{
  const n: { y?: number | null } = { y: null }; console.log({ y: 1 as number | null, ...n }); const m: { y: number } | undefined = Math.random() > 2 ? { y: 3 } : undefined; console.log({ y: 1, ...m });
}

// Spread class.
{
  class P { a = 1; b?: number; c?: string = "q"; } const p = new P(); console.log({ b: 4, c: "w", ...p });
}

// Spread cond.
{
  const on = Math.random() < 2; console.log({ a: 1, ...(on && { a: 2, b: 3 }), ...(on ? {} : { a: 9 }) }, { a: 1, ...(on ? { a: undefined } : {}) });
}

// Delete keys.
{
  function omit<T extends Record<string, any>, K extends keyof T>(o: T, k: K): Omit<T, K> { const r = { ...o }; delete r[k]; return r; } console.log(JSON.stringify(omit({ a: 1, b: 2 }, "a")), omit({ a: 1, b: "x", c: true }, "c"));
}

// Delete many.
{
  function without<T extends object>(o: T, ...ks: (keyof T)[]): Partial<T> { const r: Partial<T> = { ...o }; for (const k of ks) delete r[k]; return r; } const w = without({ a: 1, b: 2, c: "z" }, "a", "c"); console.log(w, w.a, "a" in w, Object.keys(w)); w.a = 5; console.log(w);
}

// Pick.
{
  function pick<T extends object, K extends keyof T>(o: T, ks: K[]): Pick<T, K> { const r = {} as Pick<T, K>; for (const k of ks) r[k] = o[k]; return r; } console.log(pick({ a: 1, b: 2, c: "z" }, ["a", "c"]));
}

// Compact.
{
  function compact(o: Record<string, unknown>) { const r = { ...o }; for (const k in r) if (r[k] === undefined || r[k] === null) delete r[k]; return r; } console.log(compact({ a: 1, b: undefined, c: null, d: "x" }));
}

// Rename.
{
  type Rec = { [k: string]: number }; function rename(o: Rec, a: string, b: string): Rec { const r = { ...o }; r[b] = r[a]; delete r[a]; return r; } console.log(rename({ x: 1, y: 2 }, "x", "z"));
}
