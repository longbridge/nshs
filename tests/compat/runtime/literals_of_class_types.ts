// Object literals and parsed JSON of class types: no instances, with the properties written.
class P { x = 1; y = 2; } const p: P = { x: 5, y: 6 }; console.log(p, p instanceof P, p.x + p.y, JSON.stringify(p), p.constructor === Object);
const f = (q: P) => q.x * q.y; console.log(f({ x: 2, y: 3 }), f(new P()), new P() instanceof P);
class D { id!: number; name!: string; tags?: string[]; } const ds: D[] = [{ id: 1, name: "a" }, { id: 2, name: "b", tags: ["t"] }]; console.log(ds, ds.map((d) => d.name));
const e: D = { name: "z", id: 4 }; console.log(e, Object.keys(e)); e.tags = []; console.log(e, "tags" in e, Object.keys(e));
class M { constructor(public n: number) {} dbl() { return this.n * 2; } get neg() { return -this.n; } } const m: M = { n: 4, dbl() { return this.n * 3; }, neg: 9 }; console.log(m.dbl(), m.neg, m); const ms: M[] = [new M(1), m]; for (const k of ms) console.log(k.dbl(), k.neg, k instanceof M);
class S extends P { z = 3; } const s: S = { x: 1, y: 1, z: 1 }; console.log(s instanceof P, s instanceof S, f(s), s); const sp: P = { ...new P(), x: 9 }; console.log(sp, sp instanceof P); const w: P = Object.assign({}, new P()); console.log(w, w instanceof P);
const u: P | undefined = Math.random() < 2 ? { x: 0, y: 1 } : undefined; console.log(u?.y); function g(): P { return { x: 7, y: 8 }; } console.log(g().x); const any: any = g(); console.log((any as P).y, any.x, any instanceof P);
class Box<T> { constructor(public v: T) {} } const b: Box<string> = { v: "q" }; console.log(b.v.length, b); class L { on(cb: (n: number) => void, ...r: string[]) { cb(r.length); } } const l: L = { on(cb, ...r) { cb(r.length + 10); } }; l.on((n) => console.log(n), "a", "b");
const j: D = JSON.parse('{"id":3,"name":"c"}'); console.log(j.name, j instanceof D, j);
class In { a = 1; } class Out { inn!: In; list: In[] = []; } const o = JSON.parse('{"inn":{"a":2},"list":[{"a":3}]}') as Out; console.log(o.inn.a, o.list[0].a, o);
class Me { n = 1; go() { return this.n; } } const me: Me = JSON.parse('{"n":4}'); try { me.go(); } catch (e) { console.log((e as Error).name); } const arr: D[] = JSON.parse('[{"id":1,"name":"q"}]'); console.log(arr.map(a => a.name), arr);
// In unions.
{
  class P { x = 1; } class Q { q = "a"; r?: number; } const u: P | Q = { q: "z" } as P | Q; console.log(u, u instanceof Q); const v: (P | Q)[] = [{ x: 3 }, new Q(), { q: "k", r: 1 }]; console.log(v, v.map((e) => e instanceof Q), v.map((e) => "q" in e ? e.q : e.x));
}
