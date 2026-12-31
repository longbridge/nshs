// Object literals with spreads, said to be of a class type with as.
export {};
class R {
  #b = "9";
  async json(): Promise<any> { return JSON.parse(this.#b); }
  get ok() { return true; }
  url = "u";
  status = 1;
  m() { return 1; }
}
const base = { ok: true, status: 3 };
const a = { ...base, status: 4 } as R;
console.log(a, a.ok, a.status);
const b2 = { ...base, url: "z", more: 1, m() { return 7; } } as unknown as R;
console.log(b2, b2.m(), b2.ok);
const real = new R();
const c = { ...real, status: 9 } as R;
console.log(c, c.url, c.ok, c instanceof R);
const d = { ...real } as unknown as R;
console.log(d);
const mk = (over: Partial<R> = {}) => ({ ok: true, status: 200, m: () => 5, ...over }) as R;
console.log(mk().status, mk({ status: 7 }).status, mk({ url: "l" }), mk({ m: () => 8 }).m(), mk().m());
const wm = { m: () => 3, x: 1 };
const e = { ...wm, ok: false } as unknown as R;
console.log(e.m(), e.ok, e);
const cond = Math.random() < 2;
const f = { ok: true, ...(cond ? { url: "c" } : {}), ...(cond && { status: 6 }) } as R;
console.log(f, f.url);
const g = { ...(null as Partial<R> | null), ok: false } as R;
console.log(g);
