// Listeners of CustomEvent<T> used as listeners of events.
export {};
class Event { constructor(readonly type: string) {} }
class CustomEvent<T = any> extends Event { readonly detail: T; constructor(type: string, init?: { detail?: T }) { super(type); this.detail = init?.detail as T; } }
class MouseEvent2 extends Event { x = 3; }
interface EventListener { (evt: Event): void; }
interface EventListenerObject { handleEvent(object: Event): void; }
type EventListenerOrEventListenerObject = EventListener | EventListenerObject;
interface Map2 { click: MouseEvent2; custom: CustomEvent<string>; }
class T1 {
  ls: { t: string; f: EventListenerOrEventListenerObject; once: boolean }[] = [];
  addEventListener<K extends keyof Map2>(type: K, listener: (this: T1, ev: Map2[K]) => any, options?: boolean | { once?: boolean }): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject | null, options?: boolean | { once?: boolean }): void;
  addEventListener(t: string, f: any, options?: boolean | { once?: boolean }) { if (!f) return; this.ls.push({ t, f, once: typeof options === "object" && !!options.once }); }
  dispatchEvent(e: Event): boolean {
    for (const l of [...this.ls]) if (l.t === e.type) {
      if (l.once) this.ls.splice(this.ls.indexOf(l), 1);
      const f = l.f;
      if (typeof f === "function") f.call(this, e); else f.handleEvent(e);
    }
    return true;
  }
}
const out: any[] = [];
const t = new T1();
t.addEventListener("click", (e) => out.push(["click", e.x]));
t.addEventListener("custom", (e) => out.push(["custom", e.detail.length]));

const h = (e: CustomEvent<number>) => { out.push(["h", e.detail + 1]); };
t.addEventListener("num", h as EventListener);
t.addEventListener("num", h as unknown as EventListenerOrEventListenerObject);
t.addEventListener("num", h as any, { once: true });
t.addEventListener("num", { handleEvent: h } as EventListenerObject);
t.addEventListener("num", { handleEvent: h } as any);
t.addEventListener("num", null);
class Handler { n = 0; handleEvent(e: Event) { this.n += (e as CustomEvent<number>).detail; } }
class Handler2 { n = 0; handleEvent(e: CustomEvent<number>) { this.n += e.detail; } }
const hh = new Handler(), h2 = new Handler2();
t.addEventListener("num", hh); t.addEventListener("num", h2);
t.dispatchEvent(new MouseEvent2("click"));
t.dispatchEvent(new CustomEvent("custom", { detail: "abc" }));
t.dispatchEvent(new CustomEvent("num", { detail: 10 }));
t.dispatchEvent(new CustomEvent<any>("num", { detail: 20 }));
console.log(out, hh.n, h2.n);
function listen(f: EventListenerOrEventListenerObject | undefined, e: Event) { if (!f) return "none"; if (typeof f === "function") { f(e); return "fn"; } if ("handleEvent" in f) { f.handleEvent(e); return "obj"; } return "?"; }
out.length = 0;
console.log(listen(undefined, new Event("a")), listen(h as EventListener, new CustomEvent("a", { detail: 1 })), listen({ handleEvent: h as EventListener }, new CustomEvent("a", { detail: 2 })), listen(h2, new CustomEvent("a", { detail: 3 })), out, h2.n);
const reg: Record<string, Function> = { h }; reg.h(new CustomEvent("z", { detail: 7 })); (reg["h"] as EventListener)(new CustomEvent("z", { detail: 8 }));
const table: { [k: string]: (e: any) => void } = { a: h, b: (e: CustomEvent<{ s: string }>) => { out.push(e.detail.s); } }; table.a(new CustomEvent("z", { detail: 9 })); table["b"](new CustomEvent("z", { detail: { s: "S" } }));
const evs: Event[] = [new CustomEvent("p", { detail: 1 }), new CustomEvent<any>("p", { detail: 2 })]; for (const e of evs) if (e instanceof CustomEvent) out.push(e.detail); evs.forEach(h as EventListener); evs.map(h as (e: Event) => void);
const later = (cb: (e: Event) => void) => new Promise<void>((r) => { cb(new CustomEvent("p", { detail: 5 })); r(); });
later((async (e: CustomEvent<number>) => { out.push("async" + e.detail); }) as (e: Event) => any).then(() => console.log(out));
