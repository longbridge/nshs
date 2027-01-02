// nsh-core/nshs#58
type Lang = "en" | "zh";
const names: Partial<Record<Lang, string>> = { en: "Coast" };
const upper = (s: string): string => s.toUpperCase();
for (const name of Object.values(names)) console.log(upper(name));
console.log(Object.entries(names).map(([lang, name]) => lang + upper(name)).join());

{
type Lang = "en" | "zh" | "ja";
const n: { [K in Lang]?: number } = { en: 1, zh: undefined };
console.log(Object.values(n).length, Object.entries(n).map(([k, v]) => k + (v ?? "none")).join());
const given: { a?: boolean; b?: string } = { b: "x", a: undefined };
for (const v of Object.values(given)) console.log(v === undefined, typeof v);
const kept: { a: string | undefined; z: number } = { a: undefined, z: 1 };
console.log(Object.values(kept).map((v) => v?.toString() ?? "-").join());
const arr: (number | undefined)[] = Object.values(n);
console.log(arr.length);
type AB = "a" | "b";
const m: Partial<Record<AB, number>> = { a: 1 };
for (const v of Object.values(m)) console.log(v.toFixed(1));
const b: Partial<Record<AB, boolean>> = { a: true };
for (const v of Object.values(b)) { const q: boolean = v; console.log(q); }
const e: Partial<Record<AB, { x: number }>> = { a: { x: 1 }, b: undefined };
for (const [k, v] of Object.entries(e)) console.log(k, v === undefined);
for (const [k, v] of Object.entries(m)) console.log(k, v + 1);
const nn: Partial<Record<AB, string | null>> = { a: null };
console.log(Object.values(nn).length);
}
export {};
