export {};
declare global { var counter: number; function mockable(x: number): number; interface Window { a: 1 } }
globalThis.counter = 3; counter++; console.log(counter, globalThis.counter, (globalThis as any).counter, "counter" in globalThis);
(globalThis as any).mockable = (x: number) => x * 2; console.log(mockable(4), typeof mockable, globalThis.mockable(5));
const setTimeout = globalThis.setTimeout; setTimeout(() => console.log("t"), 0);
const { parseInt: pi, Math: MM } = globalThis; console.log(pi("7"), MM.max(1, 2));
const d = new globalThis.Date(0); console.log(d.getTime(), d instanceof globalThis.Date, d instanceof Date);
type G = typeof globalThis; const gg: G = globalThis; console.log(gg.parseInt("5"), typeof gg.Math);
const h = globalThis as typeof globalThis & { extra?: string }; h.extra = "e"; console.log(h.extra, (globalThis as any).extra);
const w = globalThis as unknown as Record<string, unknown>; w["dyn"] = 1; console.log(w.dyn, typeof w["parseFloat"], w["zork"]);
const fakeNow = () => 123;
class Clock { private real = Date.now; install() { Date.now = fakeNow; } restore() { Date.now = this.real; } }
const c = new Clock(); c.install(); console.log(Date.now(), new Date().getTime() > 1000); c.restore(); console.log(Date.now() > 1000);
async function run() { const orig = Math.random; try { Math.random = () => 0.25; await Promise.resolve(); console.log(Math.random()); } finally { Math.random = orig; } console.log(Math.random() !== 0.25); }
run().then(() => { console.log("done"); });
[console.log] = [console.log];
const warn = console.warn; const errs: unknown[][] = []; console.warn = (...args: unknown[]) => { errs.push(args); }; console.warn("a", { b: 1 }); console.warn = warn; console.log(errs);
const saved = { random: Math.random, now: Date.now }; Object.assign(Math, { random: () => 1 }); console.log(Math.random()); Math.random = saved.random; console.log(Math.random() < 1);
console.log(typeof globalThis);
console.log([3, 1].map(Math.abs), Math["max"](1, 2), typeof Math.random);
