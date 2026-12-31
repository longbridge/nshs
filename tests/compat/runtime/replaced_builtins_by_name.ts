function spyOn(o: any, name: string, f: (...a: any[]) => any) { const old = o[name]; o[name] = f; return () => { o[name] = old; }; }
const undo = spyOn(Math, "random", () => 9);
console.log(Math.random()); undo(); console.log(Math.random() < 1);
const undo2 = spyOn(Date, "now", () => 9);
console.log(Date.now()); undo2(); console.log(Date.now() > 9);
const out: any[] = [];
const undo3 = spyOn(console, "log", (...a) => { out.push(a); });
console.log("x", 1); undo3(); console.log(out);
const undo4 = spyOn(globalThis, "setTimeout", (f) => { f(); return 0; });
setTimeout(() => console.log("now"), 100); undo4();
setTimeout(() => console.log("later"), 1);
Object.defineProperty(globalThis, "parseInt", { value: () => 3, configurable: true, writable: true });
console.log(parseInt("7"));
Object.assign(globalThis, { isNaN: () => "yes" }); 
(Math as any).twice = (x: number) => x * 2; console.log((Math as any).twice(4), typeof (Math as any).nope);
