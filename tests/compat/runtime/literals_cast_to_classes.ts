// Object literals said to be of a class type with as.
export {};
const t = (f: () => unknown) => { try { console.log(f()); } catch (e) { console.log((e as Error).name); } };
const later: (() => Promise<void>)[] = [];
class Hd {
  private m = new Map<string, string>();
  constructor(init?: Record<string, string>) { for (const k in init ?? {}) this.m.set(k, init![k]); }
  get(k: string): string | null { return this.m.get(k) ?? null; }
  has(k: string) { return this.m.has(k); }
}
class Res { #b: string; protected n = 3; readonly headers: Hd = new Hd(); url = "u"; redirected?: boolean;
  constructor(b: string, private st = 200) { this.#b = b; } get ok() { return this.st < 300; } get status(): number { return this.st; } get statusText(): string { return "T"; } get len(): number { return this.#b.length; }
  text(): Promise<string> { return Promise.resolve(this.#b); } async json(): Promise<any> { return JSON.parse(this.#b); } clone(): Res { return new Res(this.#b, this.st); } peek() { return this.n; } set tag(v: string) { this.url = v; } get tag() { return this.url; }
  static err(): Res { return new Res("e", 500); } same(o: Res) { return o.st === this.st; } }
const a = { ok: true, status: 200, headers: { get: (k: string) => k + "!" } } as unknown as Res;
t(() => a.ok);
t(() => a.status + 1);
t(() => a.headers.get("x"));
t(() => a.headers.has("x"));
t(() => a.statusText);
t(() => a.len);
t(() => a.url);
t(() => a.redirected);
t(() => a.peek());
t(() => a.clone());
t(() => a instanceof Res);
t(() => a.url.length);
t(() => new Res("q").same(a));
t(() => a);
t(() => Object.keys(a));
t(() => JSON.stringify(a));
t(() => a.constructor === Object);
t(() => "ok" in a);
t(() => "url" in a);
t(() => typeof a.json);
t(() => a.headers instanceof Hd);
a.url = "new";
a.redirected = false;
t(() => a);
a.tag = "tg";
t(() => a.url);
t(() => a.tag);
t(() => Object.keys(a));
const b = { ok: false, status: 404, extra: 5, json() { return Promise.resolve({ s: (this as any).status }); }, nested: { q: [1] } } as unknown as Res;
t(() => b);
t(() => (b as any).extra);
t(() => (b as any).nested.q[0]);
later.push(async () => console.log(await b.json()));
function use(r: Res) { return `${r.ok} ${r.status}`; }
t(() => use({ ok: true, status: 1 } as any));
t(() => use({ ok: true } as Partial<Res> as Res));
t(() => use(new Res("z")));
const list: Res[] = [{ status: 1 } as Res, new Res("a", 2), {} as Res];
t(() => list.map((r) => r.status));
t(() => list.map((r) => r instanceof Res));
t(() => list.filter((r) => r.ok).length);
t(() => list);
let maybe: Res | undefined = { ok: true } as Res | undefined;
t(() => maybe?.ok);
const none = (r?: Res) => r?.ok;
t(() => none());
t(() => none(maybe));
const fetchMock = async (u: string) => ({ ok: true, status: u.length, text: async () => u.toUpperCase() }) as Res;
later.push(async () => { const r = await fetchMock("abc"); console.log(r.status, await r.text()); });
class Ctl { signal = { aborted: false } as Sig; }
class Sig {
  private _a = false;
  private ls: (() => void)[] = [];
  get aborted() { return this._a; }
  onabort: (() => void) | null = null;
  addEventListener(k: string, f: () => void) { this.ls.push(f); }
}
t(() => new Ctl().signal.aborted);
t(() => new Ctl().signal.onabort);
const calls: string[] = [];
const sig = { aborted: true, addEventListener: (k: string) => { calls.push(k); } } as unknown as Sig;
sig.addEventListener("abort", () => {});
t(() => calls);
const { aborted } = sig;
t(() => aborted);
abstract class Repo {
  protected abstract key(): string;
  abstract find(id: number): string;
  name = "r";
  all() { return this.key(); }
}
const rp = { find: (id: number) => "f" + id, name: "mock" } as unknown as Repo;
t(() => rp.find(3));
t(() => rp.all());
t(() => rp.name);
class Svc {
  constructor(private r: Repo, private x: Res) {}
  go(i: number) { return this.r.find(i) + this.x.status; }
}
t(() => new Svc(rp, { status: 9 } as Res).go(1));
t(() => new Svc({ find: () => "z" } as any, { status: 9 } as any).go(1));
class Sub extends Res { extra2 = 1; get status() { return 7; } }
const sb = { status: 8, extra2: 2 } as unknown as Sub;
const sr: Res = sb;
t(() => sr.status);
t(() => sr instanceof Sub);
t(() => use(sb));
t(() => use(new Sub("m")));
class Gen<T> {
  private v: T;
  constructor(v: T) { this.v = v; }
  get value(): T { return this.v; }
  map(f: (t: T) => T) { return f(this.v); }
}
const g = { value: 5 } as unknown as Gen<number>;
t(() => g.value + 1);
t(() => g.map((x) => x));
const gs = { value: "s", map: () => "mm" } as unknown as Gen<string>;
t(() => gs.value + gs.map((x) => x));
const base = { ok: true, status: 3 };
const sp = { ...base, status: 4 } as Res;
t(() => sp.status);
t(() => sp.ok);
class Pub { x = 1; y?: number; go() { return this.x; } }
const pb = { x: 5 } as Pub;
t(() => pb.x);
t(() => pb.go());
t(() => pb.y);
t(() => pb);
const pe = {} as Pub;
t(() => pe.x);
pe.x = 3;
t(() => pe);
t(() => pe.x);
class GM { k = 1; get<T>(v: T): T { return v; } }
const gm = { k: 2 } as GM;
t(() => gm.k);
const gm2 = { get: (v: any) => v } as unknown as GM;
t(() => gm2.get(4));
t(() => gm2.get("s"));
t(() => gm.get(4));
t(() => new GM().get("w"));
const x = a as any;
t(() => x.ok);
t(() => x.nothing);
t(() => x.headers.get("p"));
const o: { ok: boolean } = a;
t(() => o.ok);
t(() => a === (a as unknown as Res));
const m = new Map<Res, number>([[a, 1]]);
t(() => m.get(a));
t(() => Res.err().status);
class G2 {
  constructor(public id = 1) {}
  get<T>(k: string, d?: T): T | undefined { return d; }
  all<T, U = string>(f: (v: T) => U, xs: T[] = []): U[] { return xs.map(f); }
  m(a = 1, b?: string) { return `${a}${b}`; }
  n(...r: number[]) { return r.length; }
}
class G3 extends G2 {
  get<T>(k: string, d?: T): T | undefined { return undefined; }
  m(a = 2) { return "g3" + a; }
}
const q1 = { id: 5, get: (k: string) => k.length, m: (a?: number, b?: string) => `lit${a}${b}`, n: (...r: number[]) => r.length + 100 } as unknown as G2;
t(() => q1.get("abc"));
t(() => q1.get<number>("ab", 1));
t(() => q1.all((x: number) => String(x), [1]));
t(() => q1.m());
t(() => q1.m(1));
t(() => q1.m(undefined, "z"));
t(() => q1.n(1, 2));
t(() => new G2().m());
t(() => new G2().n());
const q2 = { m: () => "q2" } as unknown as G3;
const q3: G2 = q2;
t(() => q3.m());
t(() => q3.m(1, "x"));
t(() => q3.get("a", 1));
t(() => new G3().m());
t(() => (new G3() as G2).m());
t(() => [new G2(), q1, q2].map((g) => g.m(3)));
class Pg { x = 1; get<T>(v: T): T { return v; } }
const pg: Pg = { x: 2, get(v) { return v; } };
t(() => pg.get("a") + pg.x);
t(() => pg);
class Late { r = { ready: true } as Rdy; s = new Rdy().list.length; }
class Rdy { private p = 0; ready = false; list = [1, 2]; }
t(() => new Late().r.ready);
t(() => new Late().s);
function fnMock<A extends unknown[], R>(impl: (...a: A) => R) { const calls: A[] = []; const f = (...a: A): R => { calls.push(a); return impl(...a); }; return Object.assign(f, { calls }); }
const get1 = fnMock((k: string) => k + "?");
const hm = { headers: { get: get1 } } as unknown as Res;
t(() => hm.headers.get("a"));
t(() => get1.calls.length);
const jf = async () => 5;
const hj = { json: jf } as unknown as Res;
t(() => hj.json === jf);
t(() => new Res("a").json === (jf as unknown));
const { json: j2 } = hj;
later.push(async () => console.log("j2", await j2()));
const real = new Res("9");
const bj = real.json.bind(real);
later.push(async () => console.log("bj", await bj()));
t(() => "json" in hj);
t(() => "text" in hj);
t(() => "text" in real);
t(() => "status" in real);
t(() => "tag" in real);
t(() => "zip" in real);
t(() => "ok" in hj);
class Resp {
  #b = "9";
  get ok() { return true; }
  url = "u";
  status = 1;
  body: string | null = "b";
  done = false;
  m(): number { return 1; }
}
const u = { status: undefined, url: null, ok: undefined, done: undefined, m: undefined } as unknown as Resp;
console.log(u);
console.log(u.status, u.url, u.ok, u.done, typeof u.m, u.status === undefined, u.url === null, !u.done, "status" in u, "body" in u, u.body, Object.keys(u));
try { u.m(); } catch (e) { console.log(e instanceof TypeError); }
const s = (o: { status?: number; url?: string | null; m?: () => number }) => ({ url: "d", ...o, done: true }) as unknown as Resp;
console.log(s({}), s({ status: 4 }), s({ url: undefined }), s({ url: null }), s({ m: () => 6 }).m(), Object.keys(s({ status: 1 })));
try { console.log(s({}).m()); } catch (e) { console.log(e instanceof TypeError); }
console.log(s({}).status, s({}).status === undefined, isNaN(s({}).status + 1), JSON.stringify(s({ status: 3 })), "status" in s({}), "status" in s({ status: 2 }));
(async () => { for (const f of later) await f(); })();
