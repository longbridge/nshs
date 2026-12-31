export {};
// restoring in various ways, in nested functions and generics
type AnyFn = (...args: any[]) => any;
class Mock { calls: any[][] = []; constructor(private o: any, private k: string, impl: AnyFn) { this.old = o[k]; const self = this; o[k] = function (...a: any[]) { self.calls.push(a); return impl(...a); }; } private old: AnyFn; restore() { this.o[this.k] = this.old; } }
const m1 = new Mock(globalThis, "setTimeout", (f, ms) => { f(); return ms; }); let n = 0; setTimeout(() => { n++; }, 50); console.log(n, m1.calls.length, m1.calls[0][1]); m1.restore();
const m2 = new Mock(Date, "now", () => 1000); console.log(Date.now(), new Date(Date.now()).toISOString()); m2.restore(); console.log(m2.calls.length, Date.now() > 1000);
const m3 = new Mock(console, "error", () => undefined); console.error("no", 1); m3.restore(); console.log(m3.calls);
const m4 = new Mock(performance, "now", () => 3); console.log(performance.now()); m4.restore();
const realRandom = Math.random; let seed = 1; Math.random = function () { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
console.log(Math.random().toFixed(6)); Math.random = realRandom;
function withFake<T>(f: () => T): T { const { now } = Date; try { Date.now = () => 42; return f(); } finally { Date.now = now; } }
console.log(withFake(() => Date.now() * 2), withFake(() => `${Date.now()}`), Date.now() > 42);
const g = globalThis as any; g.structuredThing = { a: 1 }; g.structuredThing.a++; console.log(g.structuredThing, globalThis.hasOwnProperty("structuredThing"));
g.count ??= 5; g.count += 2; g.count++; console.log(g.count); g["x" + 1] = "y"; console.log(g.x1, Object.keys(g).includes("x1"));
if (!g.__REGISTRY__) g.__REGISTRY__ = new Map<string, number>(); g.__REGISTRY__.set("a", 1); console.log(g.__REGISTRY__.get("a"));
const isBrowser = typeof (globalThis as any).window !== "undefined"; const hasProc = "Deno" in globalThis; console.log(isBrowser, hasProc);
const raf = (globalThis as any).requestAnimationFrame ?? ((f: () => void) => { f(); return 1; }); console.log(raf(() => {}));
const ctor = (globalThis as Record<string, any>)["Array"]; console.log(ctor.isArray([]), ctor.of(1).length);
for (const k of ["Map", "Set", "WeakMap", "Nope"]) { const C = g[k]; console.log(k, typeof C, C ? C.name : null); }
console.log([1, 2, 3].map(g.String), ["1", "2"].map(g.Number), g.Boolean(0), [0, 1].filter(g.Boolean));
const { log } = console; const lg = console.log; log("a"); lg("b"); [1].forEach((x) => console.log(x)); ["z"].forEach(console.log.bind(console, "p"));
console.log(Math.random === realRandom, Math.random.length, Math.random.name, g.Math.random === Math.random);
console.log(typeof globalThis.console, globalThis.console === console, globalThis["Math"].PI.toFixed(2), new globalThis.Map().size, new (globalThis as any).Set([1]).size);
