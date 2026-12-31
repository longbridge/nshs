// Type arguments inferred from `any` values.
export interface Signal<T> { (): T; set(v: T): void; update(f: (v: T) => T): void }
export function signal<T>(): Signal<T | undefined>; export function signal<T>(value: T, options?: { equals?: any }): Signal<T>;
export function signal<T>(given?: T, options?: { equals?: any }): Signal<T> { let v = given as T; const read = (): T => v; read.set = (n: T): void => { v = n; }; read.update = (f: (v: T) => T): void => { v = f(v); }; return read; }
interface Res<T> { (): T | undefined; loading(): boolean; refetch(): void }
type Src<S> = S | false | null | undefined | (() => S | false | null | undefined);
export function resource<T>(fetcher: (info: { r: boolean }) => T | Promise<T>, options?: { initialValue?: T }): Res<T>;
export function resource<S, T>(source: Src<S>, fetcher: (source: S, info: { r: boolean }) => T | Promise<T>, options?: { initialValue?: T }): Res<T>;
export function resource(a: any, b?: any, c?: any): any {
  const two = typeof b === "function"; const src = two ? (typeof a === "function" ? a() : a) : true; const r = two ? b(src, { r: false }) : a({ r: false });
  let v: any = (two ? c : b)?.initialValue, loading = false;
  if (r instanceof Promise) { loading = true; r.then((x: any) => { v = x; loading = false; }); } else v = r;
  const read = () => v; read.loading = () => loading; read.refetch = () => { }; return read;
}
export function untrack<T>(f: () => T): T { return f(); }
export function batch<T>(f: () => T): T { return f(); }
const st = signal<any>(null); st.set({ list: [1, 2, 3], user: { name: "n" } });
console.log(st().list.length, untrack(() => st().user).name, batch(() => { st.update((v) => ({ ...v, k: 1 })); return st(); }).k);
const s2 = signal(JSON.parse('{"q":[1]}')); console.log(s2().q[0]); s2.set({ q: "z" }); console.log(s2().q); s2.update((v) => v.q); console.log(s2());
const s3 = signal(st().list); s3.update((l) => [...l, 4]); console.log(s3().length); const s4 = signal(); console.log(s4());
const r1 = resource(() => st().list); console.log(r1().length, r1.loading());
const r2 = resource(async () => st().list); console.log(r2(), r2.loading());
const r3 = resource(() => st().user.name, (n) => n + "!"); console.log(r3()!.length);
const r4 = resource(() => st().user, async (u) => JSON.parse(`{"n":"${u.name}"}`)); const r5 = resource(st().user, (u: any) => fetchLike(u.name), { initialValue: { n: 0 } as any }); console.log(r5().n);
function fetchLike(n: any): any { return Promise.resolve({ n }); }
setTimeout(() => console.log(r2().length, r4().n, r5().n, r4.loading()), 0);
class VM { s = signal<any>({ a: 1 }); get a() { return untrack(() => this.s().a); } run = <T,>(f: (v: any) => T): T => f(this.s()); }
const vm = new VM(); console.log(vm.a + 1, vm.run((v) => v.a) + 1, vm.run((v) => [v.a])[0]);
function useMemo<T>(f: () => T, deps: readonly unknown[]): T { return f(); } function useState<T>(i: T | (() => T)): [T, (v: T | ((p: T) => T)) => void] { let v: any = typeof i === "function" ? (i as any)() : i; return [v, (n) => { v = n; }]; }
const [x1, setX] = useState(st().list); setX([1]); console.log(x1.length); const [x2] = useState(() => st().user); console.log(x2.name); const [x3, set3] = useState<any>(null); set3(1); set3((p: any) => p); console.log(x3);
console.log(useMemo(() => st().list.filter((n: any) => n > 1), [st()]).length, useMemo(() => { const { user } = st(); return user && user.name; }, []));
{
  const ns = [1, 2, 3], from: any = 10, into: any = {}, sep: any = "b", pairs: any[] = [["a", 1], ["b", 2]];
  console.log(ns.reduce((s: any, x) => s + x), ns.reduceRight((s, x) => s + x, from), ns.reduce((s, x) => { s[x] = x; return s; }, into)[3]);
  console.log(Object.fromEntries(pairs).b, Object.fromEntries(pairs as any).a, Object.fromEntries(new Map([["k", from]])).k, "abc".split(sep));
}
