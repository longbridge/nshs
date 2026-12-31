// The type `Function`: any function or class, used as it is.
{
  class K { v = 1; hi() { return "k"; } static tag = "T"; } class L extends K {}
  const l = new L();
  const reg = new Map<Function, string>([[K, "k"], [L, "l"]]); console.log(reg.get(l.constructor), reg.get(new K().constructor));
}
{
  class K { v = 1; hi() { return "k"; } static tag = "T"; } class L extends K {}
  const l = new L(); console.log(l.constructor.name, l.constructor === L, l.constructor === K, l.constructor.prototype === L.prototype);
  console.log(typeof l.constructor, l.constructor); const f: Function = l.constructor; console.log(f === L, f.name, f.length);
}
{
  class K { v = 1; } class L { constructor(public n: string) {} }
  const handlers = new Map<Function, (x: any) => string>(); handlers.set(K, (k: K) => "K" + k.v); handlers.set(L, (l: L) => "L" + l.n);
  function show(x: object): string { const h = handlers.get(x.constructor); return h ? h(x) : "?"; } console.log(show(new K()), show(new L("a")), show({}));
  const fs: Function[] = [K, () => 1, function named(a: number, b: number) { return a + b; }]; console.log(fs.map((f) => f.name + f.length).join());
  function isFn(x: unknown): x is Function { return typeof x === "function"; } const u: unknown = (a: number) => a * 2; if (isFn(u)) console.log(u(4), u.call(null, 5), u.apply(null, [6]), u.bind(null, 7)());
  type NonFn<T> = { [P in keyof T]: T[P] extends Function ? never : P }[keyof T]; class W { a = 1; b = "x"; m() {} } const key: NonFn<W> = "a"; console.log(key);
  type Deep<T> = T extends Function ? T : T extends object ? { readonly [P in keyof T]: Deep<T[P]> } : T; const d: Deep<{ a: { b: number }; f: () => number }> = { a: { b: 1 }, f: () => 3 }; console.log(d.a.b, d.f());
  let of: string | Function = "s"; const pick = (v: string | Function) => (typeof v === "string" ? v.length : v()); console.log(pick(of), pick(() => 9)); of = K; console.log(typeof of);
  function withF<T extends Function>(f: T): T { return f; } console.log(withF((x: number) => x + 1)(2)); const opt: { cb?: Function } = {}; console.log(opt.cb === undefined, opt.cb?.(1)); console.log((K as Function) === K, new K() instanceof (fs[0] as any));
}
{
  class Emitter {
    private listeners: Record<string, Function[]> = {};
    private once = new Set<Function>();
    on(name: string, f: Function): this { (this.listeners[name] ??= []).push(f); return this; }
    off(name: string, f: Function): void { this.listeners[name] = (this.listeners[name] ?? []).filter((l) => l !== f); }
    emit(name: string, ...args: any[]): number { let n = 0; for (const l of this.listeners[name] ?? []) { l.apply(this, args); n++; } this.listeners[name]?.forEach((l) => l(...args)); return n; }
  }
  const e = new Emitter(); const seen: string[] = []; const f = (a: number, b: string) => { seen.push(a + b); }; e.on("x", f).on("x", () => seen.push("n")); console.log(e.emit("x", 1, "b"), seen.join()); e.off("x", f); console.log(e.emit("x", 1, "b"), seen.length, e.emit("y"));
  function memo(fn: Function): Function { const cache = new Map<string, unknown>(); return function (...args: any[]) { const k = JSON.stringify(args); if (!cache.has(k)) cache.set(k, fn(...args)); return cache.get(k); }; }
  let runs = 0; const sq = memo((x: number) => { runs++; return x * x; }); console.log(sq(4), sq(4), sq(5), runs, sq.length, typeof sq);
  function pick(x: string): string; function pick(x: Function): number; function pick(x: string | Function): string | number { return typeof x === "string" ? x + "!" : x.length; }
  console.log(pick("a"), pick((a: any, b: any) => 0), pick(class { constructor(q: number) {} }));
  const typed = sq as (x: number) => number; console.log(typed(6) + 1); const back: Function = typed; console.log(back === typed, back(7));
  const u: unknown = sq; if (typeof u === "function") { const g: Function = u; console.log(g(3)); }
  const names = (cs: Function[]) => cs.map((c) => c.name); class A {} class B extends A {} console.log(names([A, B, f, Map, parseInt]), names([]).length);
  const maybe: Function | null = Math.random() > 2 ? f : null; console.log(maybe?.(1), maybe === null, maybe ?? "none"); const opt: { cb?: Function; n: number } = { n: 1, cb: () => "cb" }; if (opt.cb) console.log(opt.cb()); console.log(opt.cb && opt.cb().length, !opt.cb, !!opt.cb);
  function deco(target: Function): string { return target.name + "/" + (target.prototype !== undefined); } console.log(deco(A), deco(B)); function make(c: Function): object { return new (c as any)(); } console.log(make(B), make(B) instanceof A, make(A) instanceof (A as Function));
  type Methods<T> = { [K in keyof T as T[K] extends Function ? K : never]: T[K] }; class S1 { a = 1; m() { return "m"; } k(x: number) { return x; } } const ms: Methods<S1> = new S1(); console.log(ms.m(), ms.k(2)); type Data<T> = Pick<T, { [K in keyof T]: T[K] extends Function ? never : K }[keyof T]>; const ds: Data<S1> = { a: 3 }; console.log(ds.a);
  const table: { [k: string]: Function } = { add: (x: number, y: number) => x + y, neg: (x: number) => -x }; for (const k in table) console.log(k, table[k](5, 6), table[k].length); console.log(table["add"].call(null, 1, 2), table.neg.bind(null, 9)(), String(table.nope));
  const o: object = f; console.log(typeof o, o === f); const fo: Function = Object; console.log(fo === Object, [f].includes(f as any), new Map<Function, number>([[f, 1]]).get(f), new WeakMap<Function, number>([[A, 1]]).get(A)); switch (B as Function) { case A: console.log("A"); break; case B: console.log("B"); }
}
{
  { type Function = string; const f: Function = "s"; console.log(f.length); }
  interface Handler { fn: Function; args: any[] } const q: Handler[] = [{ fn: console.log, args: ["hi", 1] }, { fn: (x: number) => x, args: [2] }]; for (const { fn, args } of q) fn(...args); const [{ fn: g }] = q; g("d"); console.log(q[1]);
  const isF = (x: any): x is Function => typeof x === "function"; const xs: (number | string | Function)[] = [1, "a", () => 2]; console.log(xs.filter(isF).map((f) => f()), xs.filter((x) => typeof x !== "function"), xs.map((x) => (x instanceof Function ? "f" : typeof x)));
  class Btn { onClick: Function = () => {}; handlers: Function[] = []; static create(f: Function) { const b = new Btn(); b.onClick = f; return b; } fire(...a: unknown[]) { return this.onClick(...a); } } console.log(Btn.create((a: number, b: number) => a * b).fire(3, 4), new Btn().fire()); const b = new Btn(); b.onClick = b.fire; b.handlers.push(Btn, b.fire); console.log(b.handlers.length, b.onClick.name, b);
  async function run(tasks: Function[]) { const out: any[] = []; for (const t of tasks) out.push(await t()); return out; } run([async () => 1, () => 2, () => Promise.resolve("3")]).then((r) => console.log(r, r.length)); function* gen(f: Function) { yield f(1); yield f(2); } console.log([...gen((x: number) => x + 1)]);
  type A1 = Function extends (...a: any[]) => any ? 1 : 2; type A2 = (() => void) extends Function ? 1 : 2; type A3 = typeof Btn extends Function ? 1 : 2; type A4 = Exclude<string | (() => void), Function>; const t1: [A1, A2, A3, A4] = [2, 1, 1, "x"]; console.log(t1); const s = { f: (() => 1) as Function }; const { f = () => 2 } = s; console.log(f(), JSON.stringify(s), { ...s }.f(), structuredCloneLike(s)); function structuredCloneLike<T>(x: T): T { return x; }
}
