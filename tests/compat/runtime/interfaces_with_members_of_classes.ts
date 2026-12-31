// Interfaces that extend classes, as values of their classes and as type arguments.
export {};
class Emitter {
  private ls: Record<string, ((...a: any[]) => void)[]> = {}; protected p = 1; names: string[] = []; static make() { return new Emitter(); }
  on(k: string, f: (...a: any[]) => void): this { (this.ls[k] ??= []).push(f); this.names.push(k); return this; }
  emit(k: string, ...args: unknown[]) { this.ls[k]?.forEach((f) => f(...args)); return this.names.length; }
  get<T>(v: T): T[] { return [v]; }
  pick(a: number): number; pick(a: string): string; pick(a: any): any { return a; }
  get count() { return this.names.length; } set limit(n: number) { this.names.length = n; }
  opt(a = 2, b?: string) { return a + (b ?? "-"); }
}
interface Sock extends Emitter { id: string; send(s: string): boolean; readonly remote?: string }
class SockI extends Emitter implements Sock {
  id = "s1";
  sent: string[] = [];
  send(s: string) { this.sent.push(s); this.emit("send", s, 1); return true; }
}
const s: Sock = new SockI();
s.on("send", (x, n) => console.log("got", x, n)).on("b", () => {});
console.log(s.send("hi"), s.emit("send", "e", 2), s.count, s.get(4), s.get("x")[0].length, s.pick(3) + 1, s.pick("q").length, s.opt(), s.opt(3, "z"), s.remote);
s.limit = 1;
console.log(s.names, s.on("c", () => {}).id);
const e: Emitter = s;
e.emit("send", "viaE", 0);
console.log(e instanceof SockI, (e as Sock).id, (e as SockI).sent);
function useAll(xs: Sock[]) { return xs.map((x) => x.id + x.count); }
console.log(useAll([s, new SockI()]));
const arr: Emitter[] = [s];
console.log(arr[0] === s);
type Dog = { bark(): string };
interface Extra extends Emitter, Dog {}
class Ex extends Emitter implements Extra { bark() { return "w"; } }
const ex: Extra = new Ex();
console.log(ex.bark(), ex.count);
abstract class Shape {
  abstract area(): number;
  describe() { return `${this.name}:${this.area()}`; }
  constructor(readonly name: string) {}
}
interface Colored extends Shape { color: string }
class CSq extends Shape implements Colored {
  color = "red";
  constructor(private n: number) { super("sq"); }
  area() { return this.n ** 2; }
}
const cs: Colored[] = [new CSq(2), new CSq(3)];
console.log(cs.map((c) => c.describe() + c.color), cs.reduce((a, c) => a + c.area(), 0));
interface Late extends Node3 { extra: number }
const mk = (): Late => Object.assign(new Node3(4), { extra: 5 });
class Node3 {
  kids = [1, 2];
  tag = "n";
  constructor(public v: number) {}
  sum() { return this.kids.reduce((a, b) => a + b, this.v); }
}
const lt = mk();
console.log(lt.sum(), lt.extra, lt.tag, lt.kids.length);
interface ErrX extends Error { code?: string }
const er: ErrX = new Error("boom");
er.code = "E1";
console.log(er.message, er.code, er instanceof Error, er.name);
function fail(): never { const x: ErrX = new TypeError("t"); x.code = "C"; throw x; }
try { fail(); } catch (e) { const x = e as ErrX; console.log(x.code, x.message, x instanceof TypeError); }
class MyErr extends Error implements ErrX {
  constructor(m: string, public code: string) { super(m); this.name = "MyErr"; }
}
const me: ErrX = new MyErr("a", "b");
console.log(me.code, `${me}`);
interface MM extends Map<string, number> { tag?: string }
const mm: MM = new Map([["a", 1]]);
mm.set("b", 2);
console.log(mm.size, [...mm.keys()]);
