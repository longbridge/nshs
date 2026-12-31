export {};
class C { m?: Map<string, number>; list?: number[]; #p: string | null = null; opt: { a?: { b?: number } } = {}; n = 0; static inst?: C;
  get() { this.m ??= new Map(); this.m.set("a", 1); (this.list ??= []).push(1); this.#p ??= "p"; return this.m.size + this.list.length + this.#p.length; }
  deep() { this.opt.a ??= {}; this.opt.a.b ??= 4; this.opt.a.b += 1; return this.opt.a.b.toFixed(1); } static the() { return (C.inst ??= new C()); } bump() { this.n ||= 5; this.n &&= this.n + 1; return this.n; } }
const c = new C(); console.log(c.get(), c.get(), c.deep(), c.deep(), C.the() === C.the(), c.bump(), c.bump());
const arr: (number | undefined)[] = [undefined, 2]; arr[0] ??= 9; arr[1] ??= 8; console.log(arr); let i = 0; arr[i++] ||= 3; arr[i++] &&= 7; console.log(arr, i);
const groups: Record<string, string[]> = {}; for (const w of ["ab", "ac", "b"]) (groups[w[0]] ??= []).push(w); console.log(groups);
const m = new Map<string, { n?: number }>([["k", {}]]); m.get("k")!.n ??= 3; console.log(m.get("k")); function o(): { v: string | null } { console.log("o"); return ob; } const ob: { v: string | null } = { v: null }; o().v ??= "z"; o().v ??= "y"; console.log(ob);
const x: { kind: "a" | "b" | undefined; cb: ((n: number) => number) | null } = { kind: undefined, cb: null }; x.kind ??= "a"; x.cb ??= (n) => n + 1; console.log(x.kind, x.cb(1)); const v = (x.kind &&= "b"); console.log(v);
function f(opts: { a?: number; b?: string }) { opts.a ??= 1; opts.b ||= "d"; return opts.a.toFixed() + opts.b.length; } console.log(f({}), f({ a: 2, b: "" }));
let u: { q?: number[] } | undefined; u ??= {}; u.q ??= [1]; u.q.push(2); console.log(u); const t: [number | null, string] = [null, "s"]; t[0] ??= 1; console.log(t[0] + 1);
