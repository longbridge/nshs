// The array of a rest parameter is one of its own, whatever is spread.
{
  function r(...xs: number[]) { xs.push(1); xs[0] = 9; return xs; } const a = [5, 6]; console.log(r(...a), a);
  let kept: number[] = []; function k(...xs: number[]) { kept = xs; } k(...a); a.push(7); console.log(kept, a);
  class C { v: string[]; constructor(...v: string[]) { this.v = v; } } const s = ["a"]; const c = new C(...s); s.push("b"); console.log(c.v, s);
  const f = (...xs: any[]) => xs; const b: any[] = [1]; const g = f(...b); b.push(2); console.log(g);
  function tup(...t: [number, string]) { t[0] = 100; return t; } const tt: [number, string] = [1, "x"]; console.log(tup(...tt), tt);
  const h: any = (...x: any[]) => { x.push("z"); return x; }; const arr: any = [1]; console.log(h(...arr), arr, h.apply(null, arr), arr, h.call(null, ...arr), arr);
  const nf = (...x: number[]) => { x.push(0); return x.length; }; const ns = [1, 2]; console.log(nf.apply(null, ns), ns, nf(...ns, ...ns), ns);
  class D { list: number[] = []; on(...l: number[]) { this.list = l; return this; } static mk(...l: number[]) { return l; } } const dd = new D().on(...ns); dd.list.push(5); console.log(ns, D.mk(...ns) === ns);
  interface Lg { log(...m: unknown[]): unknown[] } const lg: Lg = { log(...m) { m.push("!"); return m; } }; const ms: unknown[] = ["m"]; console.log(lg.log(...ms), ms); const ro: readonly number[] = [1]; console.log(D.mk(...ro), ro, Array.of(...ns) === ns, ([] as number[]).concat(...[ns]) === ns);
}
