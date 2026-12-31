// `any` values that may be promises: awaited, given to `Promise.all` and the
// like, and iterated with `for await`.
const a: any = 5, pr: any = Promise.resolve(8), xs: any = [1, "b", pr], thenable: any = { then(r: any) { r("th"); } };
const say = (...v: any[]) => console.log(...v);
async function main() {
  say(await Promise.all(xs), await Promise.race(xs), await Promise.any(xs), await Promise.allSettled(xs));
  for (const x of await Promise.all(xs)) say(typeof x);
  const [p, q] = await Promise.all(xs); say(p, q);
  const r = await Promise.all(xs).then((v) => v.length); say(r);
  const st: any = new Set([1, pr]); say(await Promise.all(st));
  say(await Promise.all(new Set([1, Promise.resolve(2)])), await Promise.race(new Set([4])), await Promise.any(new Map([[1, 2]]).values()), await Promise.allSettled(new Set(["s"])));
  function* g() { yield 1; yield 2; } say(await Promise.all(g()));
  say(await Promise.all("ab"));
  for await (const x of xs) say(x);
  async function* ag() { yield 1; yield a; } const agv: any = ag(); for await (const x of agv) say(x);
  for await (const x of new Set([1, pr])) say(x);
  say(await thenable, await Promise.resolve(thenable), await Promise.all([thenable, a]));
  const f = async () => pr; const y = await f(); say(y + 1);
  const g1 = async () => { if (a > 3) return pr; return 1; }; say((await g1()) + 1);
  const g2 = async (): Promise<number> => pr; say((await g2()) + 1);
  const g3 = (): Promise<number> => pr; say((await g3()) + 1);
  const g4 = async (x: any) => x.y; say(await g4({ y: [1] }));
  const g5 = async () => { try { return await a.b.c; } catch (e) { return e instanceof TypeError; } }; say(await g5());
  const h = await Promise.resolve(1).then(async () => xs).then((v) => v[1]); say(h);
  const w = await Promise.resolve(a).then((v) => v + 1, (e) => e); say(w);
  const c = await Promise.reject(new Error("q")).catch((e) => e.message); say(c);
  const z: string = await (Promise.resolve("z") as any); say(z.length);
  const all = await Promise.all([a, Promise.resolve("s")]); say(all);
  const d = await Promise.all([1, 2].map(async (i) => xs[i])); say(d);
  const e = await Promise.all(Object.keys({ k: 1 }).map((k) => a[k])); say(e);
  const np = new Promise<any>((res) => res(pr)); say(await np);
  const nq = new Promise((res) => res(a)); say(await nq);
  const u = await (a as Promise<number>); say(u);
  const dyn: any = async (v: any) => v; say(await dyn(3), (await dyn({ k: 1 })).k);
  say(await (async () => { for (const x of xs) if (x === "b") return x; })());
}
async function more() {
  const f: any = () => 3, g: any = async () => { }, h: any = async () => "x";
  const v = await (f() as Promise<number>); say(v + 1); await (g() as Promise<void>); await (f() as Promise<void>);
  say(await (h() as Promise<string>), (await (h() as Promise<any>)).length);
  const rej: any = { then(_: any, r: any) { r(new Error("no")); } };
  say(await Promise.all([rej, 1]).catch((e) => e.message), (await Promise.allSettled([rej, thenable])).map((r) => r.status));
  const pl = thenable as PromiseLike<string>; say((await pl).length); say(await Promise.all([pl, 1]));
}

main().then(more).then(library).catch((e) => say("failed", e.message));
async function library() {
  const xs: any = [1, "b", { c: 2 }], es: any = [["k", 1], ["l", { z: 3 }]];
  const r1 = await Promise.resolve(a); console.log(r1 + 1);
  const pr: any = Promise.resolve(8);
  console.log(await a, await pr, (await Promise.resolve(pr)) + 1);
  const all = await Promise.all(xs); console.log(all.length, all[1]);
  const all2 = await Promise.all([a, 1, pr] as any[]); console.log(all2);
  const [q, w] = await Promise.all([a, 1]); console.log(q + w);
  const [q2, w2] = await Promise.all([pr, Promise.resolve("s")]); console.log(q2 + w2);
  const all3 = await Promise.all([1, 2].map(() => a)); console.log(all3[0] + 1);
  const all4 = await Promise.all([1, 2].map(async (x) => xs[x])); console.log(all4[1].c);
  console.log([1, 2].map(() => a), [1, 2].map((i) => xs[i])[1].c);
  const m = new Map<string, any>(es); console.log(m.get("l").z);
  const m2 = new Map(es); console.log(m2.size, m2.get("k"));
  const m3 = new Map(es as [string, any][]); console.log(m3.get("l").z);
  const st = new Set(xs); console.log(st.size, st.has("b"));
  console.log(Object.fromEntries(es).l.z, Array.from(xs).length, Array.from(xs, (x: any) => x.c)[2]);
  console.log(await Promise.race(xs), await Promise.any(xs), (await Promise.allSettled(xs))[1]);
  const as = async () => a; console.log((await as()) * 2);
  const as2 = async (): Promise<any> => pr; console.log((await as2()) * 2);
  async function as3() { if (a) return xs; return 1; } console.log((await as3())[2].c);
  async function as4() { return JSON.parse('{"a":[1]}'); } console.log((await as4()).a[0]);
  const as5: () => Promise<number> = async () => a; console.log((await as5()) + 1);
  console.log(await Promise.resolve(1).then(() => a).then((x) => x + 1));
  console.log(await Promise.resolve(1).then(() => pr).then((x) => x + 1));
  console.log(await new Promise<number>((r) => r(a)), await new Promise((r) => r(pr)));
  console.log(await Promise.reject(a).catch((e) => e + 1));
  function sig<T>(v: T) { let c = v; return { get: () => c, set: (n: T) => { c = n; } }; }
  const s1 = sig<any>(1); s1.set("x"); console.log(s1.get().length);
  const s2 = sig(a); s2.set([1]); console.log(s2.get()[0]);
  const s3 = sig(JSON.parse("[1,2]")); console.log(s3.get().length);
  function useMemo<T>(f: () => T, d?: any[]): T { return f(); }
  console.log(useMemo(() => xs[2].c, []) + 1, useMemo(() => JSON.parse('{"x":{"y":2}}')).x.y);
  const u = useMemo(() => { const o = JSON.parse('{"x":1}'); return o; }, [a]); console.log(u.x);
  function useP<T>(f: () => T | Promise<T>): T | undefined { const r = f(); return r instanceof Promise ? undefined : r; }
  console.log(useP(() => a), useP(() => pr), useP(() => xs[2])!.c);
  const cbk = useMemo(() => () => xs[2], []); console.log(cbk().c);
  console.log([1, 2].reduce((s, i) => { s[i] = i; return s; }, {} as any)[2]);
  console.log([1, 2, 3].flatMap((i) => (i > 1 ? xs : a)).length);
  console.log([3, 1, 2].filter(() => a).length, [1, 2].find((i) => xs[i].c), [1].some(() => a), [3, 1, 2].sort((x, y) => a * (x - y)));
  for (const x of await Promise.all(xs)) console.log(typeof x);
  for await (const x of xs) console.log(typeof x);
  const o1 = Object.values(JSON.parse('{"a":1}')); console.log(o1);
  const g = Array.from({ length: 2 }, (_, i) => xs[i + 1]); console.log(g[1].c);
}
