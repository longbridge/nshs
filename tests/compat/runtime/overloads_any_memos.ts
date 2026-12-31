// Overloads for signals, memos and resources, whose implementation looks at
// the value it is given.
type Accessor<T> = () => T;
interface Opt<T> { equals?: false | ((a: T, b: T) => boolean); initialValue?: T }
interface Resource<T> { (): T | undefined; loading(): boolean; state: string }
interface Init<T> extends Resource<T> { (): T }
type Info = { n: number };
function computed<T>(fn: (info: Info) => Promise<T>, options: Opt<T> & { initialValue: T }): Init<T>;
function computed<T>(fn: (info: Info) => Promise<T>, options?: Opt<T>): Resource<T>;
function computed<T>(fn: (previous: T | undefined) => T, options?: Opt<T>): Accessor<T>;
function computed<R>(fn: (arg: any) => R, options?: any): any {
  let prev: any = undefined;
  const v: unknown = fn({ n: 1 } as any);
  if (v instanceof Promise) {
    let val: any = options?.initialValue;
    const read = () => val;
    read.state = "pending";
    read.loading = () => read.state === "pending";
    v.then((x: any) => { val = x; read.state = "ready"; });
    return read;
  }
  prev = v;
  return () => prev;
}
interface Item { id: number; tags: string[]; next?: Item }
const store: any = { items: [{ id: 1, tags: ["a"] }, { id: 2, tags: [] }], n: 3, user: null };
const s = () => store;
const c1 = computed(() => s().items); console.log(c1().length, c1()[0].tags);
const c2 = computed(() => s().items.length > 0); console.log(c2());
const c3 = computed(() => s().items.map((x: any) => x.id)); console.log(c3());
const c4 = computed(() => { for (const i of s().items) { if (i.id === 2) return i; } return null; }); console.log(c4());
const c5 = computed(() => { switch (s().n) { case 3: return s().items[0]; default: return "none"; } }); console.log(c5().id);
const c6 = computed(() => { try { return s().user.name; } catch { return "err"; } }); console.log(c6());
const c7 = computed(() => s().user?.name ?? "anon"); console.log(c7());
const c8 = computed(() => s().n as number); console.log(c8() + 1);
const c9 = computed(() => ({ a: s().n, b: 1 })); console.log(c9().a, c9().b);
const c10 = computed(() => [s().n, 1]); console.log(c10()[0], c10().length);
const c11 = computed(() => c1()[0]); console.log(c11().id);
const c12 = computed(() => computed(() => s().n)()); console.log(c12());
const c13 = computed((p) => s().n); console.log(c13());
const c14 = computed((p: any) => s().n + 1, { equals: false }); console.log(c14());
const c16: Accessor<number> = computed(() => s().n); console.log(c16() * 2);
const c17: Accessor<Item[]> = computed(() => s().items); console.log(c17()[0].tags.length);
const c18 = computed(() => () => s().n); console.log(c18()());
const c19 = computed(() => { const { items, n } = s(); return n ? items : []; }); console.log(c19().length);
const c20 = computed(() => { let r; if (s().n) r = s().items; return r; }); console.log(c20().length);
const p1 = computed(() => Promise.resolve(s().n)); console.log(p1(), p1.loading());
const p2 = computed(async () => s().items, { initialValue: [] as any[] }); console.log(p2().length, p2.loading());
const p3 = computed(async ({ n }) => { const v = await s(); return v.n + n; }); console.log(p3.loading());
const p4 = computed(async () => { const r = JSON.parse('{"k":[1,2]}'); return r; }); console.log(p4.state);
setTimeout(() => console.log(p1(), p2().length, p3(), p4()?.k, p1.loading()), 1);
function user<T>(sel: (x: any) => T) { const c = computed(() => sel(s())); return c(); }
console.log(user((x) => x.n), user((x) => x.items)[1].id, user((x) => "q"));
class Store {
  data: any = { a: { b: 1 } };
  private c = computed(() => this.data.a);
  get b() { return this.c().b; }
  sel<T>(f: (d: any) => Promise<T>): string; sel<T>(f: (d: any) => T): T; sel(f: (d: any) => any): any { const r = f(this.data); return r instanceof Promise ? "p" : r; }
  static of<T>(f: () => Promise<T>): string; static of<T>(f: () => T): T; static of(f: () => any): any { const r = f(); return r instanceof Promise ? "p" : r; }
}
const st = new Store(); console.log(st.b, st.sel((d) => d.a.b) + 1, st.sel((d) => Promise.resolve(d)), st.sel((d) => ({ d })).d.a, Store.of(() => store.n) + 1, Store.of(async () => 1));
interface Api { get<T>(f: () => Promise<T>): Resource<T>; get<T>(f: () => T): T }
const api: Api = { get(f: () => any): any { const r = f(); return r instanceof Promise ? { state: "p" } : r; } };
console.log(api.get(() => store.n) + 1, api.get(async () => store.n).state, api.get(() => store.items)[0].id);
type FN = { (f: () => Promise<number>): string; (f: () => number): string };
const fnn: FN = (f: () => any): any => typeof f(); console.log(fnn(() => store.n), fnn(() => store.items));
const rec: any = computed(() => (store.n > 1 ? (store.n > 10 ? rec() : 0) : 1)); console.log(rec());
const rec2: Accessor<any> = computed(() => (store.n > 10 ? rec2() : store)); console.log(rec2().n);
