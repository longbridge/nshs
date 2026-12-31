export {};
declare global { var __n: number | undefined; var __s: string | null; var __m: Map<string, number[]> | undefined; var __o: { a?: number; b: string } | undefined; }
if (globalThis.__n === undefined) { globalThis.__n = 1; } console.log(globalThis.__n + 1); __n = undefined; function init() { globalThis.__n = 7; } init(); console.log(globalThis.__n);
globalThis.__s = "x"; console.log(globalThis.__s.length, __s!.length); for (let i = 0; i < 2; i++) { if (__s) console.log(__s.length); __s = i ? "abc" : null; } console.log(__s);
const m = (globalThis.__m ??= new Map()); m.set("a", [1]); globalThis.__m.get("a")?.push(2); console.log(m === globalThis.__m, __m!.get("a"));
globalThis.__o = { b: "q" }; globalThis.__o.a = 3; if (globalThis.__o.a) console.log(globalThis.__o.a.toFixed(1)); console.log(globalThis.__o, __o?.b);
(globalThis as any).Map ??= class {}; (globalThis as any).structuredClone ??= (x: any) => x; console.log(new Map([[1, 2]]).size, structuredClone({ a: 1 }));
if (!(globalThis as any).Promise) { (globalThis as any).Promise = {}; } (globalThis as any).zork ||= { v: 1 }; (globalThis as any).zork.v++; console.log((globalThis as any).zork);
function get() { if (!globalThis.__o) globalThis.__o = { b: "new" }; return globalThis.__o; } __o = undefined; console.log(get().b, get() === get());
class DB { static get inst(): DB { return ((globalThis as any).__db ??= new DB()); } id = 4; } console.log(DB.inst === DB.inst, DB.inst.id);
const g = globalThis as unknown as { prisma: DB | undefined }; const db = g.prisma ?? new DB(); if (!g.prisma) g.prisma = db; console.log(g.prisma === db, g.prisma.id);
globalThis.__n = 3; globalThis.__n++; globalThis.__n += 2; console.log(__n, delete (globalThis as any).__n, globalThis.__n);
