// Object literals in arrays, objects and unions, said to be of types with classes with as.
export {};
{
class Hd { private m = new Map<string, string>(); get(k: string) { return this.m.get(k) ?? null; } }
class Res {
  #b = "1";
  private st = 200;
  readonly headers = new Hd();
  constructor(st = 200) { this.st = st; }
  get ok() { return this.st < 300; }
  get status() { return this.st; }
  async json(): Promise<any> { return JSON.parse(this.#b); }
}
class Pt { constructor(public x: number, public y: number) {} len() { return this.x + this.y; } }
const tern = (b: boolean) => (b ? { ok: true } : new Res(500)) as Res;
console.log(tern(true).ok, tern(false).status);
const arr = [{ ok: true }, { ok: false, status: 1 }] as unknown as Res[];
console.log(arr.map((r) => r.status), arr[0] instanceof Res);
arr.push(new Res(4));
console.log(arr.map((r) => r.status));
const rec = { a: { ok: true } } as unknown as Record<string, Res>;
console.log(rec.a.ok, Object.keys(rec));
interface Ctx { res: Res; n: number; list?: Res[]; pt: Pt | null }
const nested = { res: { ok: true, headers: { get: () => "h" } }, n: 1, pt: { x: 1 } } as unknown as Ctx;
console.log(nested.res.ok, nested.res.status, nested.res.headers.get("a"), nested.pt?.x, nested.pt?.y, nested.pt instanceof Pt);
const n2 = { res: { status: 3 }, n: 1, list: [{ status: 4 }, { status: 5 }], pt: null } as unknown as Ctx;
console.log(n2.list?.map((r) => r.status + 1), n2.res.status, n2);
function use(rs: Res[], c?: Ctx) { return rs.length + (c?.res.status ?? 0); }
console.log(use([{ status: 2 }] as any), use([], { res: { status: 9 } } as any));
const t2 = [{ status: 2 }, 5] as unknown as [Res, number];
console.log(t2[0].status + t2[1]);
const mp = new Map([["a", { status: 6 } as Res]]);
console.log(mp.get("a")?.status);
const plain = [{ a: 1 }] as { a: number }[];
console.log(plain);
const pp = { a: { b: 1 } } as { a: { b: number; c?: string } };
console.log(pp.a.c, pp);
const un = { kind: "a", v: { x: 1 } } as { kind: "a"; v: { x: number } } | { kind: "b"; w: Pt };
console.log(un.kind);
const deep = { data: { items: [{ pt: { x: 1, y: 2 } }] } } as unknown as { data: { items: { pt: Pt }[] } };
console.log(deep.data.items[0].pt.x, JSON.stringify(deep));
try { deep.data.items[0].pt.len(); } catch (e) { console.log(e instanceof TypeError); }
interface Env { res: Res; name: string; on: boolean; go(a: number): string; cb: (() => void) | null; opt?: number }
const env = { res: { status: 1 } } as unknown as Env;
console.log(env, env.name, env.on, env.cb, env.opt, "name" in env, "go" in env, Object.keys(env), JSON.stringify(env));
try { env.go(1); } catch (e) { console.log(e instanceof TypeError); }
env.name = "set";
console.log(env, "name" in env);
const envs = [{ name: "e", go: (a: number) => "g" + a, res: { ok: true } }] as unknown as Env[];
console.log(envs[0].go(2), envs[0].res.ok, envs);
type Ev = { type: "a"; res: Res; n: number } | { type: "b"; s: string } | null;
const evs = [{ type: "a", res: { status: 1 } }, { type: "b" }, null] as unknown as Ev[];
for (const e of evs) console.log(e === null ? null : e.type === "a" ? [e.res.status, e.n] : e.s);
const both = { r: { status: 3 } } as unknown as { r: Res | null; q?: { c: Ctx | undefined } };
console.log((both.r as Res).status, both.q?.c);
const q2 = { q: { c: { n: 3 } } } as unknown as typeof both;
console.log(q2.q?.c?.n, q2.q?.c?.res, q2.r);
}
{
class Res {
  #b = "1";
  private st = 200;
  constructor(st = 200) { this.st = st; }
  get ok() { return this.st < 300; }
  get status() { return this.st; }
  async json(): Promise<any> { return JSON.parse(this.#b); }
}
interface Api { get(u: string): Promise<Res> }
class Cl {
  constructor(private f: (u: string) => Promise<Res> = async () => new Res()) {}
  async load(u: string) { const r = await this.f(u); if (!r.ok) throw new Error("HTTP " + r.status); return r.json(); }
}
const ok = (b: unknown, status = 200) => ({ ok: status < 300, status, json: async () => b }) as Res;
const bad = { ok: false, status: 503 } as Res;
const api: Api = { get: async (u) => (u === "x" ? bad : ok({ u })) };
(async () => {
  console.log(await new Cl().load("a"), await new Cl(async (u) => ok([u])).load("b")); try { await new Cl(async () => bad).load("c"); } catch (e) { console.log((e as Error).message); }
  try { await bad.json(); } catch (e) { console.log(e instanceof TypeError); } console.log(await (await api.get("q")).json(), (await api.get("x")).status);
  const f = globalThis as any; f.fetch2 = async () => ({ ok: true, status: 7 } as unknown as Res); const r: Res = await f.fetch2(); console.log(r.status, r.ok, r instanceof Res);
  const xs = await Promise.all([ok(1), new Res(404), bad].map(async (r) => [r.ok, r.status, r instanceof Res])); console.log(xs);
  const e = { ...bad, ok: true }; console.log(e);  
  const w = new WeakMap<Res, string>([[bad, "bad"]]); console.log(w.get(bad)); for (const k in bad) console.log(k);
  const pr = { status: 1 } as Partial<Res> as Res; console.log(pr.ok ?? "none", pr.status); const nn: Res | null = Math.random() < 2 ? ({ ok: true } as Res) : null; console.log(nn?.ok, nn?.status); class S2 extends Res { x = 1; } const s2 = { x: 3 } as S2; console.log(s2.x, s2.ok, (s2 as Res).status); switch (typeof s2.json) { case "undefined": console.log("no json"); }
  const tern = (b: boolean) => (b ? { ok: true } : new Res(500)) as Res; console.log(tern(true).ok, tern(false).status); const arr = [{ ok: true }, { ok: false, status: 1 }] as Res[]; console.log(arr.map((r) => r.status));
  const nested = { res: { ok: true }, n: 1 } as { res: Res; n: number }; console.log(nested.res.ok, nested.res.status);
})();
}
