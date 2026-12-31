export {};
function quiet(c: Console) { const old = c.log; c.log = () => {}; return () => { c.log = old; }; }
const back = quiet(console); console.log("not seen"); back(); console.log("seen");
Object.defineProperty(Math, "random", { value: () => 0.3, configurable: true, writable: true }); console.log(Math.random());
const d = Object.getOwnPropertyDescriptor(Date, "now")!; Date.now = () => 1; console.log(Date.now()); Object.defineProperty(Date, "now", d); console.log(Date.now() > 1);
const log = jestLike(console, "log"); console.log("x"); log.restore(); console.log(log.calls);
function jestLike<T extends object, K extends keyof T>(obj: T, key: K) { const orig = obj[key]; const calls: unknown[][] = []; obj[key] = ((...a: unknown[]) => { calls.push(a); }) as T[K]; return { calls, restore: () => { obj[key] = orig; } }; }
const g = globalThis as any; const st = g.setTimeout; delete g.setTimeout; console.log(typeof setTimeout, "setTimeout" in globalThis); g.setTimeout = st; console.log(typeof setTimeout);
const timers = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout }; Object.assign(globalThis, { setTimeout: (f: () => void) => { f(); return 5; }, clearTimeout: (n: any) => console.log("clear", n) });
const id = setTimeout(() => console.log("sync"), 1); clearTimeout(id); Object.assign(globalThis, timers); setTimeout(() => console.log("async"), 1); console.log("end");
const { random } = Math; const M = Math; M.random = () => 2; console.log(Math.random(), M.random(), random() < 1); M.random = random;
let performanceNow = 0; performance.now = () => performanceNow++; console.log(performance.now(), performance.now());
globalThis.console.log("a", globalThis.Math.random() <= 1); globalThis.console.log = (x: any) => console.info("L", x); console.log("b");
