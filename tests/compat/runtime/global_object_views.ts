export {};
(globalThis as { hook?: (x: number, s: string) => string }).hook = (x, s) => s + x; console.log((globalThis as any).hook(1, "a"));
(globalThis as unknown as { list: number[] }).list = []; const l = (globalThis as unknown as { list: number[] }).list; l.push(4); console.log(l, (globalThis as any).list);
(globalThis as any).onDone = (ok: boolean) => console.log("done", ok); (globalThis as unknown as { onDone(ok: boolean): void }).onDone(true);
declare global { var __cache: Map<string, number> | undefined; } globalThis.__cache ??= new Map(); globalThis.__cache.set("a", 1); console.log(__cache?.get("a"), globalThis.__cache.size);
const w = globalThis as unknown as Record<string, (n: number) => number>; w.dbl = (n) => n * 2; w["tpl"] = (n) => n * 3; console.log(w.dbl(2), w["tpl"](2));
Math.random = () => 0.5; Date.now = () => 1; Math.max = (...n) => n.length; console.log(Math.max(4, 5, 6)); console.info = (...a) => console.log("i", ...a); console.info(1, 2);
globalThis.setTimeout = ((f: () => void) => { f(); return 1; }) as unknown as typeof setTimeout; setTimeout(() => console.log("now"), 10);
