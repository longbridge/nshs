export {};
const f: (...args: [number, string]) => string = (a, b) => a + b;
console.log(f(1, "z"));
type Ev = { a: [number]; b: [string, boolean]; c: [] };
class Em<M extends Record<string, unknown[]>> {
  hs: { [K in keyof M]?: ((...args: M[K]) => void)[] } = {};
  on<K extends keyof M>(k: K, f: (...args: M[K]) => void) { (this.hs[k] ??= []).push(f); }
  emit<K extends keyof M>(k: K, ...args: M[K]) { for (const h of this.hs[k] ?? []) h(...args); }
}
const e = new Em<Ev>();
e.on("a", (n) => console.log("a", n + 1)); e.on("b", (s, b) => console.log("b", s.length, !b)); e.on("c", () => console.log("c"));
e.emit("a", 1); e.emit("b", "xx", false); e.emit("c");
function memo<A extends unknown[], R>(fn: (...args: A) => R): (...args: A) => R { let n = 0; return (...args: A) => { n++; console.log("call", n); return fn(...args); }; }
const m = memo((a: number, b: string) => b.repeat(a)); console.log(m(2, "q"));
const m0 = memo(() => 7); console.log(m0());
function later<A extends unknown[]>(cb: (...a: A) => void, ...a: A) { return () => cb(...a); }
later((x, y) => console.log(x, y), 1, "two")();
type P = Parameters<(...args: [number, string]) => void>; const p: P = [1, "a"]; console.log(p);
function partial<H, T extends unknown[], R>(fn: (h: H, ...t: T) => R, h: H): (...t: T) => R { return (...t) => fn(h, ...t); }
console.log(partial((a: number, b: number, c: string) => a + b + c, 1)(2, "c"));
const opt = memo((a: number, b?: string) => a + (b ?? "-")); console.log(opt(1), opt(1, "k"));
const many = memo((...xs: number[]) => xs.length); console.log(many(1, 2, 3));
function debounce<F extends (...args: any[]) => void>(f: F): (...args: Parameters<F>) => void { return (...args) => f(...args); }
debounce((x: number, y: string) => console.log("deb", x, y))(1, "y");
const pipe = <A extends any[], B, C>(f: (...a: A) => B, g: (b: B) => C) => (...a: A): C => g(f(...a));
console.log(pipe((a: number, b: number) => a * b, (n) => "=" + n)(3, 4));
class Bus<T extends Record<string, any[]>> { private m = new Map<keyof T, ((...a: any[]) => void)[]>(); on<K extends keyof T>(k: K, f: (...a: T[K]) => void) { const l = this.m.get(k) ?? []; l.push(f as (...a: any[]) => void); this.m.set(k, l); } emit<K extends keyof T>(k: K, ...a: T[K]) { this.m.get(k)?.forEach((f) => f(...a)); } }
const bus = new Bus<{ hi: [string, number]; no: [] }>(); bus.on("hi", (s, n) => console.log(s, n)); bus.on("no", () => console.log("no")); bus.emit("hi", "s", 3); bus.emit("no");
