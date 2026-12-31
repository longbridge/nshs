export {};
declare global { var __cb: ((n: number, s: string) => string) | undefined; var __st: "a" | "b"; var __list: { id: number; tags?: string[] }[]; }
globalThis.__cb = (n, s) => s.repeat(n); console.log(globalThis.__cb(2, "x"), __cb?.(1, "y")); globalThis.__st = "a"; __st = "b"; console.log(__st, globalThis.__st);
globalThis.__list = []; globalThis.__list.push({ id: 1 }); __list = [...__list, { id: 2, tags: ["q"] }]; console.log(__list.length, globalThis.__list[1].tags?.[0]);
async function f() { globalThis.__cb = undefined; await null; const c = globalThis.__cb as ((n: number, s: string) => string) | undefined; return c?.(1, "z") ?? "none"; } f().then((x) => { console.log(x); __cb = (n) => String(n); console.log(__cb(5, "")); });
const real = globalThis.setTimeout; globalThis.setTimeout = ((cb: () => void, ms?: number) => { console.log("t", ms); return real(cb, 0); }) as typeof setTimeout; setTimeout(() => { console.log("fired"); globalThis.setTimeout = real; console.log(setTimeout === real); }, 500);
(globalThis as any).setTimeout = (cb: () => void) => { cb(); return 1; }; setTimeout(() => console.log("sync"), 1); globalThis.setTimeout = real;
const oldLog = console.log; const lines: string[] = []; console.log = (...a: unknown[]) => { lines.push(a.join(" ")); }; console.log("x", 1); console.log = oldLog; console.log(lines);
let calls = 0; console.log(calls);
const parse = JSON.parse; (globalThis as any).total ??= 0; (globalThis as any).total += 5; (globalThis as any).total ||= 9; (globalThis as any).total &&= 6; console.log((globalThis as any).total, parse("[1]"));
if (typeof globalThis.structuredClone !== "function") { (globalThis as any).structuredClone = (x: any) => JSON.parse(JSON.stringify(x)); } console.log(structuredClone([1]));
function toB() { __st = "b"; } __st = "a"; toB(); try { console.log(globalThis.__st); } catch (e) { console.log("b"); }
