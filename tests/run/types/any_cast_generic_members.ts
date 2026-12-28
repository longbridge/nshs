class Box<T> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } }
interface Has { box(): Box<any> }
class H { box(): Box<number> { return new Box(5); } }
const a: any = new H();
const h = a as Has; console.log(h.box().get(), h.box().v);
interface Taker { take(b: Box<any>): string }
class K { take(b: Box<number>): string { const n: number = b.get(); return `n${n + 1}`; } }
const k = (new K() as any) as Taker; console.log(k.take(new Box<any>(4)));
try { console.log(k.take(new Box<any>("x"))); } catch (e) { console.log(e.name); }
interface F { b: Box<any> }
class FF { b: Box<string> = new Box("s"); }
console.log(((new FF() as any) as F).b.get());
