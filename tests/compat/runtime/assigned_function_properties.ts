// Object.assign gives a function the properties itself, whatever its type says of them.
{
  type T = { (): number; label?: string; n: number };
  const h: any = () => 5; h.label = "L"; h.n = 1;
  const t = h as T; console.log(t(), t.label, t.n, Object.keys(t), typeof t); t.n = 2; console.log(h.n, t === h);
  const t2: T = h; t2.label = "M"; console.log(h.label, t.label);
}
{
  interface T { (): number; label?: string }
  function reg(t: T) { Object.assign(t, { label: "x" }); }
  const t: T = () => 1; reg(t); console.log(t.label);
  function f() { return 1; } f.a = 1; const g = Object.assign(f, { b: 2 }); console.log(g === f, "b" in f, Object.keys(f)); g.a = 9; console.log(f.a);
  const p = () => 3; const q = Object.assign(p, { z: 1 }); console.log((q as unknown) === p, (p as any).z, q()); const m = new Map<unknown, number>([[p, 1]]); console.log(m.get(q));
}
{
  type T = { (): number; z: number };
  const p: any = () => 3; p.z = 1; const q: T = p; console.log(q(), q.z);
  const r = p as (() => number) & { z: number }; console.log(r(), r.z);
  function id<F, U>(f: F, u: U): F & U { return f as any; } const s = id(() => 4, { w: 1 }); console.log(s());
  s.w = 2; console.log(s.w, (s as any).w, s);
  interface W { (n: number): string; get(k: string): number; title: string; on?(): void }
  const w: W = Object.assign((n: number) => "n" + n, { get(k: string) { return k.length; }, title: "T" });
  console.log(w(1), w.get("abc"), w.title, w.on?.(), w); w.title = "U"; console.log(w.title, { w }, [w]);
  const over = Object.assign((a: number, b?: string, ...r: boolean[]) => [a, b, r.length], { v: 1 }); console.log(over(1), over(1, "b", true, false), over.call(null, 2), over.length);
  const as = Object.assign(async (x: number) => x * 2, { tag: "async" as const }); as(4).then((v) => console.log(v, as.tag));
  const cbs = [Object.assign((x: number) => x + 1, { id: 1 }), Object.assign((x: number) => x - 1, { id: 2 })]; console.log([1, 2].map(cbs[0]), cbs.map((c) => c.id), cbs.map((c) => c(10)));
  class K { h = Object.assign(() => this.n, { reset: () => { this.n = 0; } }); n = 5; } const k = new K(); console.log(k.h()); k.h.reset(); console.log(k.h());
}
