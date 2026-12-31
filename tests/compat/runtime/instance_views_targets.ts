// Event targets whose listeners are cast by parameter.
export {};
class Event { readonly type: string; constructor(type: string) { this.type = type; } }
class CustomEvent<T = any> extends Event {
  readonly detail: T;
  constructor(type: string, init?: { detail?: T }) { super(type); this.detail = init?.detail as T; }
}
type Fn = (e: Event) => void;
class ET {
  private m: Record<string, (Fn | { handleEvent(e: Event): void })[]> = {};
  addEventListener(t: string, f: Fn | { handleEvent(e: Event): void } | null) { if (f) (this.m[t] ??= []).push(f); }
  removeEventListener(t: string, f: Fn | { handleEvent(e: Event): void } | null) { this.m[t] = (this.m[t] ?? []).filter((x) => x !== f); }
  dispatchEvent(e: Event) { for (const f of this.m[e.type] ?? []) { if (typeof f === "function") f.call(this, e); else f.handleEvent(e); } return true; }
  count(t: string) { return this.m[t]?.length ?? 0; }
}
const t = new ET();
const h = (e: CustomEvent<number>) => { console.log("h", e.detail + 1); };
t.addEventListener("n", h as Fn);
t.dispatchEvent(new CustomEvent("n", { detail: 41 }));
t.removeEventListener("n", h as Fn);
console.log(t.count("n"));
t.addEventListener("n", h as unknown as Fn);
t.removeEventListener("n", h as Fn);
console.log(t.count("n"));
t.addEventListener("n", h as (e: Event) => void);
t.dispatchEvent(new CustomEvent<number>("n", { detail: 1 }));
interface EL { (e: Event): void } interface EO { handleEvent(e: Event): void }
type ELO = EL | EO;
const ls: ELO[] = [];
function on(l: ELO) { ls.push(l); }
function fire(e: Event) { ls.forEach((l) => typeof l === "function" ? l(e) : l.handleEvent(e)); }
on(((e: CustomEvent<{ id: string }>) => console.log("id", e.detail.id)) as EL);
on(((e: CustomEvent) => console.log("any", e.detail.id)) as ELO);
on((e) => console.log("plain", e.type));
on({ handleEvent: ((e: CustomEvent<{ id: string }>) => console.log("obj", e.detail.id)) as (e: Event) => void });
on({ handleEvent(e: CustomEvent<{ id: string }>) { console.log("meth", e.detail.id); } } as EO);
fire(new CustomEvent("q", { detail: { id: "7" } }));
fire(new CustomEvent<any>("q", { detail: { id: "8" } }));
class Sub extends CustomEvent<{ id: string }> { extra = 1; }
fire(new Sub("q", { detail: { id: "9" } }));
const sub = ((e: Sub) => { console.log(e.extra, e.detail.id); }) as (e: Event) => void;
sub(new Sub("q", { detail: { id: "10" } }));
class Comp { n = 0; onDetail(e: CustomEvent<number>) { this.n += e.detail; } bind() { on(this.onDetail.bind(this) as EL); on(((e: CustomEvent<number>) => this.onDetail(e)) as EL); } }
ls.length = 0; const c = new Comp(); c.bind(); fire(new CustomEvent("z", { detail: 5 })); console.log(c.n);
const asy = (async (e: CustomEvent<string>) => { await null; console.log("async", e.detail); return e.detail; }) as (e: Event) => Promise<string>;
asy(new CustomEvent("x", { detail: "as" })).then((v) => console.log(v));
