// Small programs as people write them.

// Date compare.
{
  const a = new Date(1000), b = new Date(2000);
  console.log(a < b, a > b, a <= b, a >= b, +a, b.getTime() - a.getTime());
  const l = [b, a].sort((x, y) => x < y ? -1 : x > y ? 1 : 0); console.log(l.map(d => d.getTime()));
}

// Throw string.
{
  try { throw "boom"; } catch (e) { console.log(typeof e, e === "boom", String(e)); }
  try { throw { code: 3 }; } catch (e: any) { console.log(e.code); }
  try { throw 42; } catch (e) { console.log(e); }
}

// Reject string.
{
  const f = async () => { throw "why"; };
  f().catch((e) => console.log(typeof e, e));
  new Promise<void>((_, rej) => rej("no")).catch((e) => console.log(e === "no"));
  Promise.reject({ a: 1 }).catch((e: any) => console.log(e.a));
}

// Switch typeof.
{
  function k(v: string | number | boolean) { switch (typeof v) { case "string": return v.length; case "number": return v.toFixed(1); default: return !v; } }
  console.log(k("abc"), k(2), k(true));
}

// Const typeof.
{
  function g(v: string | number) { const t = typeof v; if (t === "string") return "s"; return "n"; }
  console.log(g(1), g("a"));
}

// Interface as record.
{
  interface P { a: number; b: number }
  function sum(r: Record<string, unknown>) { return Object.keys(r).length; }
  type Q = { a: number };
  const q: Q = { a: 1 }; console.log(sum(q));
  function h<T extends Record<string, any>>(r: T) { return Object.keys(r); }
  const p: P = { a: 1, b: 2 }; console.log(h(p));
}

// In on unknown.
{
  function n(v: unknown) { if (typeof v === "object" && v !== null && "n" in v) return String(v.n); return "-"; }
  console.log(n({ n: 4 }), n({}), n(3));
}

// Dictionary property narrowing.
{
  const d: Record<string, string | undefined> = { x: "ab" };
  if (d.x) console.log(d.x.length);
  if (d["x"] !== undefined) console.log(d["x"].length);
}

// Destructured discriminant.
{
  type S = { kind: "a"; v: number } | { kind: "b"; s: string };
  function r(s: S) { const { kind } = s; if (kind === "a") return s.v + 1; return s.s.toUpperCase(); }
  console.log(r({ kind: "a", v: 1 }), r({ kind: "b", s: "x" }));
}

// Array as tuple.
{
  const parts = "a=b".split("=") as [string, string]; const [x, y] = parts; console.log(x, y);
}

// FromEntries.
{
  console.log(JSON.stringify(Object.fromEntries([["a", 1], ["b", 2]])));
  console.log(JSON.stringify(Object.fromEntries(new Map([["a", 1]]))));
  console.log(JSON.stringify(Object.fromEntries(["x", "y"].map((k) => [k, k.length]))));
}

// Rest of any.
{
  const o: any = { a: 1, b: 2, c: 3 }; const { a, ...rest } = o; console.log(a, JSON.stringify(rest));
}

// Spread any args.
{
  const w = <T extends (...a: any[]) => any>(f: T) => (...args: any[]) => f(...args);
  console.log(w((a: number, b: number) => a + b)(1, 2));
}

// Field arrow before.
{
  class A { f = () => this.x; x = 3; } console.log(new A().f());
}

// Any to record writes.
{
  const o: any = { a: 1 }; const m: Record<string, any> = o; m.b = 2; console.log(o.b, Object.keys(o).length);
  const arr: any = [1, 2]; const na: number[] = arr; na.push(3); console.log(arr.length);
}

// Spread undefined.
{
  const a = { x: 1, y: 2 }; const b: { y?: number } = { y: undefined }; const c = { ...a, ...b }; console.log(c.y, "y" in c);
}

// Nan key.
{
  const m = new Map<any, number>([[NaN, 1]]); console.log(m.get(NaN), new Set<any>([NaN, NaN]).size);
}

// Destructure iterator.
{
  const it = [1, 2, 3][Symbol.iterator](); const [f1] = it; console.log(f1, it.next().value);
}

// ToString assigned.
{
  const o: any = {}; o.toString = () => "me"; console.log(`${o}`, "" + o);
}

// Json alias.
{
  const J = JSON.stringify; console.log(J({ a: 1 }));
  const { parse } = JSON; console.log(parse("[1]").length);
}

// Captured let timer.
{
  let timer: number | null = null; const stop = () => { if (timer) { console.log(timer + 1); timer = null; } }; timer = 4; stop(); stop();
}

// Guard filter.
{
  const isS = (x: unknown): x is string => typeof x === "string"; const mixed: (string | number)[] = [1, "a"]; console.log(mixed.filter(isS).map((s) => s.length));
}

// Union arrays.
{
  function len(v: string | string[]) { return v.length; } console.log(len("abc"), len(["a"]));
  function fl(v: number[] | string[]) { let n = 0; for (const x of v) n += String(x).length; return n; } console.log(fl([10, 2]), fl(["abc"]));
}

// Widen arrays.
{
  const ns: number[] = [1, 2]; const w: (number | string)[] = ns; console.log(w.length); const an: readonly unknown[] = ns; console.log(an[1]);
}

// Untyped map.
{
  const m = new Map(); m.set("a", 1); m.set("b", [2]); console.log(m.get("a") + 1, m.get("b").length, m.size);
}

// Constructor fields.
{
  class A { x; constructor() { this.x = 4; } } console.log(new A().x + 1);
}

// Parse reviver.
{
  console.log(JSON.parse('{"a":1,"b":{"c":2}}', (k, v) => typeof v === "number" ? v * 2 : v).b.c);
}

// Flat mixed.
{
  console.log([1, [2, 3]].flat().length, [[1], [2, 3]].flat(), ["a b", "c"].flatMap((s) => s.split(" ")));
}

// Reduce into object.
{
  const c = ["a", "b", "a"].reduce<Record<string, number>>((m, k) => { m[k] = (m[k] || 0) + 1; return m; }, {}); console.log(JSON.stringify(c));
  const c2 = ["a", "b", "a"].reduce((m, k) => { m[k] = (m[k] || 0) + 1; return m; }, {} as Record<string, number>); console.log(JSON.stringify(c2));
}

// Nested empty arrays.
{
  const g = [[], [0]]; console.log(g.length, g[1][0]); const st = { items: [] as string[] }; st.items.push("a"); console.log(st.items);
}

// Generic omit.
{
  function omit<T extends Record<string, any>, K extends keyof T>(o: T, k: K): Omit<T, K> { const r = { ...o }; delete r[k]; return r; } console.log(JSON.stringify(omit({ a: 1, b: 2 }, "a")));
}

// Match slice.
{
  const mm = "2024-05".match(/(\d+)-(\d+)/); if (mm) { const [, yy, mo] = mm; console.log(yy, mo, mm.slice(1).map(Number)); }
}

// Freeze.
{
  const fz = Object.freeze({ a: 1 }); console.log(Object.isFrozen(fz), fz.a);
}

// For var.
{
  const fs: (() => number)[] = []; for (var i = 0; i < 3; i++) fs.push(() => i); console.log(fs.map((f) => f()));
}

// Holes.
{
  const h = new Array(3); console.log(h.length, h.map(() => 1).length, [...h].map((_, i) => i)); console.log(Array.from({ length: 3 }, (_, i) => i * 2)); console.log(new Array(3).fill(0));
}

// String of map.
{
  console.log(String(new Map()), String(new Set()), String(Promise.resolve()), Object.prototype.toString.call([]), String({}));
}

// Date parse.
{
  console.log(new Date("2024-01-02T03:04:05+02:00").toISOString(), new Date("2024/06/15").getMonth(), new Date("Jan 5, 2024").getDate(), new Date("2024/01/02 03:04:05").getHours());
}

// Bigint parse.
{
  console.log(BigInt("0xff"), BigInt(" 12 "), BigInt(""), BigInt(5) * 2n);
}

// Keyof param.
{
  function get<T, K extends keyof T>(o: T, k: K): T[K] { return o[k]; } function pluck<T>(l: T[], k: keyof T) { return l.map((x) => x[k]); } console.log(get({ a: 1 }, "a"), pluck([{ a: 1 }, { a: 2 }], "a"));
}

// For in.
{
  const o2 = { a: 1, b: "x" }; for (const k in o2) console.log(k, o2[k as keyof typeof o2]);
}

// Entries of array.
{
  for (const [i, v] of Object.entries(["a", "b"])) console.log(i, v); console.log(Object.entries({ a: 1 }).flat());
}

// Head tail.
{
  const [hd, ...tl] = [1, 2, 3] as readonly number[]; console.log(hd, tl);
}

// Some non boolean.
{
  const vals: any[] = [0, "a", null]; console.log(vals.filter((x) => x), vals.some((x) => x), vals.find((x) => x), vals.every((x) => x));
}

// A11 error name.
{
  class E1 extends Error { get name() { return "E1"; } } console.log(new E1("x").name, String(new E1("x")));
}

// Timers type.
{
  const tt: ReturnType<typeof setTimeout> = setTimeout(() => {}, 1); clearTimeout(tt); console.log("ok");
}

// ValueOf plus.
{
  const v: any = { valueOf() { return 4; } }; console.log(v + "", "a" + v, `${v}`);
  class M { constructor(public n: number) {} valueOf() { return this.n; } toString() { return "M"; } } const m = new M(3); console.log("" + m, `${m}`, +m, (m as any) + 1); const d = new Date(0); console.log(("" + d).length > 20, typeof (d as any + 1));
  const e: any = new Error("x"); console.log("" + e, e + "!"); const arr: any = [1, [2, 3], null]; console.log("" + arr); arr.push(arr); console.log(String(arr));
  let s = "x"; s += v; console.log(s);
}

// Throw subclass checks.
{
  class Abort extends Error {} try { throw new Abort("q"); } catch (e) { if (e instanceof Abort) console.log("abort", e.message); else throw e; }
}

// Class key order.
{
  class K { b = 1; a = 2; c?: number; constructor() { this.c = 3; } } console.log(Object.keys(new K()), JSON.stringify(new K()));
  class L { a?: number; b: number; constructor() { this.b = 1; this.a = 2; } } console.log(Object.keys(new L()));
  class M { constructor(public z: number, public y: number) {} q = 5; } console.log(Object.keys(new M(1, 2)));
}

// Function returns order.
{
  interface R { id: number; name: string } function mk(): R { return { name: "n", id: 1 }; } console.log(JSON.stringify(mk()), mk());
}

// Error name.
{
  class E1 extends Error { get name() { return "E1"; } } console.log(new E1("x").name, String(new E1("x")));
  class E2 extends Error { name = "E2"; } console.log(String(new E2("x")), `${new E2("y")}`);
}

// Tags.
{
  console.log(String(new Map()), String(new Set()), String(Promise.resolve()), `${new WeakMap()}`, String({}), String([new Map(), {}]), String(function* () {}()));
  class T { get [Symbol.toStringTag]() { return "T"; } } console.log(String(new T()), `${{ [Symbol.toStringTag]: "Q" }}`);
}

// ToString any.
{
  const o: any = {}; o.toString = () => "me"; console.log(`${o}`, "" + o, [o, o].join("+"), String([o]));
  const v: any = { valueOf() { return 4; } }; console.log(v + 1, v * 2, v > 3, `${v}`);
  const w: any = { [Symbol.toPrimitive](h: string) { return h === "number" ? 7 : "p:" + h; } }; console.log(+w, `${w}`, w + "");
}

// Iterator.
{
  const it = [1, 2, 3].values(); const [q] = it; console.log(q, it.next().value, it.next().done); const m = new Map([[1, 2], [3, 4]]); const mi = m.entries(); const [e1] = mi; console.log(e1, mi.next().value);
  for (const x of it) console.log(x); const it2 = [1, 2, 3][Symbol.iterator](); for (const x of it2) { if (x === 1) break; } console.log(it2.next().value);
}

// Any record.
{
  const o: any = { a: 1 }; const m: Record<string, any> = o; m.b = 2; console.log(o.b, m === o); const arr: any = [1, 2]; const na: number[] = arr; na.push(3); console.log(arr.length, na === arr);
  const cfg: any = JSON.parse('{"l":[1],"d":{"x":1}}'); const l: any[] = cfg.l; l.push(2); const d: Record<string, number> = cfg.d; d.y = 2; console.log(JSON.stringify(cfg));
}

// Reduce any.
{
  function group(xs: any[]): Record<string, any[]> { const r: any = {}; for (const x of xs) { (r[x.k] = r[x.k] || []).push(x.v); } return r; } console.log(group([{ k: "a", v: 1 }, { k: "a", v: 2 }]));
}
