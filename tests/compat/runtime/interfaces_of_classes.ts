// Interfaces that extend classes: fields, methods, accessors and overloads of the class.
export {};
{
class Event {
  private _t: string; readonly stamp = 5; cancelled = false;
  constructor(t: string) { this._t = t; }
  get type(): string { return this._t; }
  preventDefault(): void { this.cancelled = true; }
  get defaultPrevented(): boolean { return this.cancelled; }
}
interface Msg extends Event { readonly data: string }
class MsgE extends Event implements Msg { constructor(readonly data: string) { super("m"); } }
const f = (m: Msg) => m.type + m.data;
const m = new MsgE("d");
console.log(f(m), m.stamp);
const g = (m: Msg) => { m.preventDefault(); return m.defaultPrevented; };
console.log(g(m), m.cancelled);
const e: Event = m;
const mm: Msg = m;
const back: Event = mm;
console.log(back.type, back === m, back instanceof MsgE);
const h = (e: Event) => e.type;
console.log(h(mm));
const l = (e: Event) => { const x = e as Msg; return x.data + x.type; };
console.log(l(m));
}
{
class A { a = 1; get g(): number { return this.a + 1; } m(x: number): string { return "m" + x; } }
interface IX extends A { b: string }
class X extends A implements IX { b = "b"; }
const x: IX = new X();
console.log(x.a, x.g, x.m(3), x.b);
x.a = 5;
console.log(x.g);
interface IY extends IX { c?: number }
const y: IY = new X();
console.log(y.a, y.c, y.b);
function use(i: IX) { return i.a + i.b; }
console.log(use(y), use(new X()));
const fl = ((i: IX) => i.b + i.g) as (a: A) => string;
console.log(fl(new X()));
interface Gen<T> extends Array<T> { extra?: string }
interface IB<T> extends Box<T> { more: T }
class Box<T> { constructor(public v: T) {} get(): T { return this.v; } }
class BB<T> extends Box<T> implements IB<T> { constructor(v: T, public more: T) { super(v); } }
const ib: IB<number> = new BB(1, 2);
console.log(ib.v + ib.more + ib.get());
}
