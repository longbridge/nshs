// What `a?.b?.c` tells of `a.b` in the rest of the chain, its arguments and closures, and in conditions.
{
  class N { next: N | null = null; constructor(readonly v: number) {} add(n: number) { return this.v + n; } }
  const n = new N(1); n.next = new N(2); n.next.next = new N(3);
  console.log(n.next?.next?.add(n.next.next.v));
  let x: N | null = new N(5); x.next = new N(6);
  function t(a: N | null) {
    console.log(a?.next?.next?.add(a.next.next.v + a.next.v + a.v));
    console.log(a?.next?.next?.next?.add(a.next.next.next.v));
  }
  t(n); t(null); t(x);
  interface D { d: number } interface C { c(n: number): number; k: number }
  interface S { b?: (C & D)[] }
  function q(a: S | undefined) {
    console.log(a?.b?.[0]?.c(a.b[0].d));
    if (a?.b?.length) console.log(a.b.length);
    console.log(a?.b !== undefined && a.b.length);
  }
  q(undefined); q({}); q({ b: [] }); q({ b: [{ c(n) { return n + this.k; }, k: 4, d: 5 }] });
  interface P { b?: { c?: { d: number; f?: (n: number) => number; m: Map<string, number> } } }
  function r(a: P | null) {
    if (a?.b?.c) console.log(a.b.c.d);
    console.log(a?.b?.c?.f?.(a.b.c.d));
    a?.b?.c?.m.forEach((v, k) => { console.log(k, v, a.b?.c?.d); });
    console.log(a?.b?.c !== undefined && a.b.c.d);
    console.log(a?.b?.c?.d === 3 ? a.b.c.d : "no");
    console.log(a?.b?.c?.m.get(String(a.b.c.d)));
    console.log(a?.b?.c?.["d"], a?.b?.["c"]?.f?.call(null, a.b.c.d));
  }
  r(null); r({}); r({ b: {} }); r({ b: { c: { d: 3, m: new Map([["3", 33]]) } } }); r({ b: { c: { d: 4, m: new Map(), f: (n) => n * 2 } } });
  const holder: { cur: N | undefined } = { cur: n };
  console.log(holder.cur?.next?.next?.add(holder.cur.next.next.v), holder.cur?.next?.add(holder.cur.next.v));
}
{
  class N { next: N | null = null; items: { d: number; c(n: number): number }[] = []; cb: ((n: number) => number) | null = null;
    constructor(readonly v: number) {} add(n: number) { return this.v + n; } self(): N | null { return this.next; }
    inner() { return this.next?.next?.add(this.next.next.v + this.next.v); }
    lam() { return () => this.next?.next?.add(this.next.next.v); }
  }
  const mk = (...vs: number[]) => { let h: N | null = null; for (const v of vs.reverse()) { const n = new N(v); n.next = h; h = n; } return h; };
  const a = mk(1, 2, 3, 4)!;
  console.log(a.inner(), a.lam()(), mk(1)!.inner(), mk(1, 2)!.lam()());
  a.next!.items = [{ d: 7, c(n) { return n * 2; } }];
  a.next!.cb = (n) => n + 100;
  console.log(a.next?.items[0]?.c(a.next.items[0].d), a.next?.["items"]?.[0]?.c(a.next.items[0].d), a.next?.cb?.(a.next.cb(1)));
  async function f(x: N | undefined) { return x?.next?.add(await Promise.resolve(x.next.v)); }
  f(a).then(v => console.log(v)); f(undefined).then(v => console.log(v)); f(mk(9)!).then(v => console.log(v));
  function* g(x: N | undefined) { yield x?.next?.add(x.next.v); const r: number = yield 0; yield x?.next?.next?.add(r + x.next.next.v); }
  const it = g(a); console.log(it.next().value, it.next().value, it.next(5).value);
  function gen<T extends { k?: { j?: { z: number; f(n: number): number } } }>(t: T | null) { return t?.k?.j?.f(t.k.j.z); }
  console.log(gen({ k: { j: { z: 2, f: (n: number) => n * 3 } } }), gen(null));
  const list: { p?: { q?: number[] } }[] = [{ p: { q: [1, 2] } }, {}, { p: {} }];
  for (const l of list) console.log(l.p?.q?.map((x) => x + l.p!.q!.length), l.p?.q?.map((x) => x + (l.p?.q?.length ?? 0)), l?.p?.q?.concat(l.p.q), l.p?.q?.reduce((s, x) => s + x, l.p.q[0]));
  const m = new Map<string, { t?: { u: string } }>([["a", { t: { u: "z" } }], ["b", {}]]);
  for (const k of ["a", "b", "c"]) { const e = m.get(k); console.log(e?.t?.u.padEnd(e.t.u.length + 1, "-"), e?.t?.u.replace(/z/, () => e.t!.u + "!")); }
  let cur: N | null = a; let sum = 0;
  while (cur?.next?.next) { sum += cur.next.next.v; cur = cur.next; } console.log(sum);
  const st: { s: { t: string | null } | null } = { s: { t: "abc" } };
  console.log(st.s?.t?.slice(st.s.t.length - 1), st.s?.t?.charAt(st.s.t.length - 1), `${st.s?.t?.concat(st.s.t, `${st.s.t}`)}`);
  if (st.s?.t != null) console.log(st.s.t.length); if (typeof st.s?.t === "string") console.log(st.s.t.length); if (st.s?.t === "abc") console.log(st.s.t);
  if (!st.s?.t) console.log("none"); else console.log(st.s.t.length);
  const ok = st.s?.t && st.s.t.length > 2; console.log(ok);
  function guard(q?: { w?: { e: number | string } }) { if (typeof q?.w?.e !== "number") return "no"; return q.w.e.toFixed(1); } console.log(guard(), guard({ w: { e: 1 } }), guard({ w: { e: "a" } }));
}
