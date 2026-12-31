// Functions given to overloaded functions: what they take and give is what
// the implementation gives and reads.
type Cb<T> = (v: T) => void;
const a: any = 5, o: any = { f: (n: any) => typeof n, g(x: any) { return x; } };
function on(e: "num", f: Cb<number>): string; function on(e: "str", f: Cb<string>): string; function on(e: string, f: Cb<any>): string { f(e === "num" ? 1 : "one"); return e; }
const seen: any[] = []; function note(v: any): void { seen.push(v); } const keep = (v: any) => { seen.push(v); };
on("str" as any, note); on("num", note); on("str", keep); on("str" as any, keep); on("str" as any, (v: any) => note(v)); on("str" as any, () => note(0)); on("str" as any, (v?: any) => note(v)); console.log(seen);
function call(f: (x: number) => number): string; function call(f: (x: string) => string): string; function call(f: (x: any) => any): string { return typeof f("k") + typeof f(1); }
console.log(call(o.g), call(o.f), call((x: any) => x), call(() => a), call(() => 1));
function id(x: any): any { return x; } console.log(call(id), call(id as any)); function gid<T>(x: T): T { return x; } console.log(call(gid));
function run(f: () => void): any; function run(f: (x: number) => string, n: number): any; function run(f: any, n?: any): any { return f(n); }
console.log(run(() => { o.b = 1; }) ?? "none", run((x) => "v" + x, 2), run(async () => { }) instanceof Promise, run(() => a), run(() => { if (a) return; }));
let n = 0; run(() => n++); run(() => { n += 2; }); console.log(n);
class Bus { private hs: any[] = []; on(e: "open", f: () => void): this; on(e: "data", f: (d: string, n: number) => void): this; on(e: "error", f: (e: Error) => void): this; on(e: string, f: (...xs: any[]) => void): this { this.hs.push([e, f]); return this; } emit(e: string, ...xs: any[]) { for (const [k, f] of this.hs) if (k === e) f(...xs); } }
const bus = new Bus(); bus.on("open", () => console.log("open")).on("data", (d, n) => console.log(d.length, n)).on("data", (d) => console.log(d)).on("error", (e) => console.log(e.message)).on("open", o.f).on("data", note); bus.emit("open"); bus.emit("data", "abc", 2); bus.emit("error", new Error("x")); console.log(seen.length);
