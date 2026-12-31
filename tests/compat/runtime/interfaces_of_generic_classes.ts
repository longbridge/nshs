// Interfaces that extend generic classes, and such interfaces as type arguments.
export {};
// generic bases, interfaces extending such, generic interfaces
class Box<T> {
  constructor(protected v: T, public tag = "t") {}
  get(): T { return this.v; }
  set(v: T) { this.v = v; }
  map<U>(f: (t: T) => U): Box<U> { return new Box(f(this.v)); }
  get size() { return 1; }
  static of<T>(v: T) { return new Box(v); }
}
interface IB<T> extends Box<T> { extra: T[] }
interface INum extends Box<number> { neg(): number }
interface Deep extends INum { deep: true }
class B1 extends Box<string> implements IB<string> { extra = ["e"]; }
class B2 extends Box<number> implements Deep { deep = true as const; neg() { return -this.v; } }
const i1: IB<string> = new B1("x");
console.log(i1.get(), i1.extra, i1.tag, i1.size, i1.map((s) => s.length).get());
const i2: Deep = new B2(4, "q");
i2.set(5);
console.log(i2.neg(), i2.get() + 1, i2.deep, i2.tag);
const i3: INum = i2;
const bb: Box<number> = i3;
console.log(bb === i2, bb.get(), bb instanceof B2, i3 instanceof Box);
function gen<T>(b: IB<T>): T[] { return [b.get(), ...b.extra]; }
console.log(gen(i1));
// late order and events
type Handler<E extends Evt> = (e: E) => void;
interface Click extends Evt { x: number; y: number }
interface Custom<D> extends Evt { readonly detail: D }
class Evt {
  private stopped = false;
  static readonly NONE = 0;
  readonly time: number = 7;
  target: object | null = null;
  constructor(readonly type: string, init?: { bubbles?: boolean }) { this.bubbles = init?.bubbles ?? false; }
  bubbles: boolean;
  stop() { this.stopped = true; }
  get isStopped() { return this.stopped; }
}
class ClickE extends Evt implements Click {
  constructor(public x: number, public y: number) { super("click"); }
}
class CustomE<D> extends Evt implements Custom<D> {
  constructor(t: string, readonly detail: D) { super(t, { bubbles: true }); }
}
class Target {
  private m = new Map<string, Handler<any>[]>();
  on<E extends Evt>(t: string, h: Handler<E>) { this.m.set(t, [...(this.m.get(t) ?? []), h]); }
  fire(e: Evt) { e.target = this; for (const h of this.m.get(e.type) ?? []) { h(e); if (e.isStopped) break; } return !e.isStopped; }
}
const tg = new Target();
tg.on<Click>("click", (e) => { console.log(e.x + e.y, e.type, e.time, e.target === tg); e.stop(); });
tg.on("click", () => console.log("never"));
tg.on("c", (e: Custom<{ a: number }>) => console.log(e.detail.a, e.bubbles));
console.log(tg.fire(new ClickE(1, 2)), tg.fire(new CustomE("c", { a: 9 })));
const cast = (e: Evt) => (e as Click).x ?? "none";
console.log(cast(new ClickE(3, 0)));
function isClick(e: Evt): e is Click { return e.type === "click"; }
const evs: Evt[] = [new ClickE(5, 6), new Evt("z")];
for (const e of evs) console.log(isClick(e) ? e.y : e.type);
console.log(evs.filter(isClick).map((c) => c.x));
const h2 = (e: Click | Custom<string>) => ("detail" in e ? e.detail : e.x);
console.log(h2(new ClickE(8, 8)), h2(new CustomE("k", "dd")));
const part: Partial<Click> = { x: 1 };
console.log(part.x, part.type);
type CK = Pick<Click, "x" | "type">;
const ck: CK = new ClickE(4, 4);
console.log(ck.x, ck.type);
const { x, type } = new ClickE(1, 1) as Click;
console.log(x, type);
console.log(Object.keys(new ClickE(1, 2) as Click).length, JSON.stringify(new ClickE(1, 2) as Click));
interface Over extends Evt { stop(): void; type: "over"; time: number }
class OverE extends Evt implements Over {
  declare type: "over";
  constructor() { super("over"); }
  stop() { super.stop(); console.log("stopped"); }
}
const ov: Over = new OverE();
ov.stop();
console.log(ov.isStopped, ov.type === "over");
(ov as Evt).stop();
interface TE extends TypeError { path: string }
const mkErr = (p: string): TE => Object.assign(new TypeError("bad"), { path: p });
try { throw mkErr("a/b"); } catch (e) { const t = e as TE; console.log(t.path, t.message, t instanceof TypeError); }
