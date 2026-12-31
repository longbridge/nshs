// Tuples with optional elements have the elements they were made with: their
// length, how they are printed, spread and passed on.
{
  type P = [number, string?];
  const a: P = [1]; const b: P = [1, "x"]; const c: P = [1, undefined];
  console.log(a.length, b.length, c.length, a, b, c);
  console.log(JSON.stringify(a), JSON.stringify(b), a[1], b[1]);
  const [n, s = "def"] = a; console.log(n, s);
  function f(...r: [string, boolean?]) { return r.length; }
  console.log(f("a"), f("a", true));
  const d = [...a, 2]; console.log(d.length);
  for (const x of a) console.log(x);
  const m = new Map<string, P>([["k", [3]]]); console.log(m.get("k"), m.get("k")!.length);
  function g(p: P) { p[1] = "set"; return p; } console.log(g([9]));
}
{
  type Q = [string, number?, boolean?];
  const xs: Q[] = [["a"], ["b", 1], ["c", 2, true]];
  for (const [n, k, f] of xs) console.log(n, k, f);
  console.log(xs, JSON.stringify(xs), xs.map((q) => q.length));
  const one: [string] = ["z"]; const wide: Q = one; console.log(wide, wide.length, wide[1], wide[2]);
  const two: [string, number] = ["y", 5]; const w2: Q = two; console.log(w2, w2.length, w2[1]);
  const nums: [number, number?] = [1]; console.log(nums.length, nums[1] ?? "none", nums);
  const nn: [number, number] = [3, 4]; const no: [number, number?] = nn; console.log(no[1], no.length, no);
  function ret(b: boolean): [string, Error?] { return b ? ["ok"] : ["no", new Error("bad")]; }
  const [r1, e1] = ret(true); console.log(r1, e1 === undefined); const [r2, e2] = ret(false); console.log(r2, e2?.message);
  const parsed: Q = JSON.parse('["p"]'); console.log(parsed, parsed.length, parsed[2]);
  const an: any = xs[0]; console.log(an.length, an[1], Array.isArray(an)); const back = an as Q; console.log(back === xs[0], back.length);
  const fn = (...a: [string, number?]) => a.length + ":" + JSON.stringify(a); console.log(fn("s"), fn("s", 2));
  type Args = [url: string, opts?: { retry: number }];
  function call(...args: Args) { const [url, opts] = args; return `${url} ${opts?.retry ?? 0} ${args.length}`; }
  console.log(call("u"), call("u", { retry: 3 }));
  const args: Args = ["v"]; console.log(call(...args)); console.log([...args, "more"]);
  xs[0][1] = 8; console.log(xs[0], xs[0].length);
  if (xs[2].length === 3) console.log("full", xs[2][1]);
  const u: unknown = xs[2]; console.log(u); const s: string | Q = xs[2]; console.log(typeof s === "string" ? s : s[0]);
  class K { p: Q = ["init"]; set(v: number) { this.p[1] = v; } } const k = new K(); k.set(4); console.log(k.p, k);
  const m = new Map<string, [number, string?]>(); m.set("a", [1]); m.get("a")![1] = "t"; console.log(m); const o = { t: [1] as [number, string?] }; console.log(o, { ...o }.t.length); console.log(xs.flat());
  function many(...r: unknown[]) { return r.length; } console.log(many(...args), many(...xs[2]), many(1, ...args)); console.log(...args);
  const cb = (a: string, b?: { retry: number }) => a + (b ? b.retry : "-"); console.log(cb(...args));
}
