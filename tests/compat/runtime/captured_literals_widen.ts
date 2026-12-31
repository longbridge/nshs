// Constants of literals used in functions and classes around which they are: their types widen.
export {};
function m() { const y = 4, s = "s"; const k: "a" | "b" = "a" as "a" | "b";
  const g = () => { let z = y; z = 5; let u = s; u = "t"; let l = k; const p: "a" | "b" = l; const h = () => { let w = y; w++; return w; }; return [z, u, p, h()]; }; console.log(g());
  const d = (v = y, w = s, x = k) => { v = 9; w = "w"; const q: "a" | "b" = x; return [v, w, q]; }; console.log(d(), d(1, "2", "b"));
  class C { f(a = y, b = s) { a = 6; return [a, b]; } g({ c = y, d: { e = s } = {} } = {}) { return [c, e]; } } console.log(new C().f(), new C().f(1, "z"), new C().g(), new C().g({ c: 1, d: { e: "e" } }));
  const [r = y] = [] as number[]; const lit = { t: y } as const; const j = lit.t; let jj = j; jj = 4; console.log(r, jj);
}
m();
{
  const log: string[] = [];
  const t = <T,>(n: string, v: T): T => { log.push(n); return v; };
  function o3(a = t("a", 1), b = 3, c = a + b) { return [a, b, c]; } console.log(o3(), log);
  const y = 4, s = "s"; function o4(b = y, c = s, { d = s } = {}) { b = 5; c = "x"; return [b, c, d]; } console.log(o4(1, "q", { d: "w" }));
}
