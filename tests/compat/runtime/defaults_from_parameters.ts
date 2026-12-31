// Defaults of parameters taken from earlier parameters, without types written.
export {};
{
class Response2 { constructor(public status: number, public ok = status < 300) {} }
class HttpError extends Error {
  constructor(public response: Response2, public status = response.status, readonly text = `s${status}`, public both = [status, text.length]) { super("http " + status); }
}
const e = new HttpError(new Response2(404));
console.log(e.status, e.text, e.both, e.message, e.response.ok);
console.log(new HttpError(new Response2(200), 5).text);
function f(a: string, b = a.length, c = b * 2, d = { b, c }) { return `${a} ${b} ${c} ${d.b + d.c}`; }
console.log(f("abc"), f("abc", 1), f("abc", 1, 1), f("a", 1, 2, { b: 9, c: 9 }));
const g = (a: number[], b = a[0], c = a.map((x) => x + b)) => [b, c];
console.log(g([1, 2]), g([3], 4));
class M {
  k = 3;
  m(a: number, b = a + this.k, c = () => a + b) { return c(); }
  static s(a: string, b = a.toUpperCase()) { return a + b; }
}
console.log(new M().m(1), new M().m(1, 2), M.s("q"));
const o = { m(a: number, b = a + 1) { return a * b; } };
console.log(o.m(3), o.m(3, 3));
async function af(a: string, b = a + "!") { return b; }
af("x").then((v) => console.log(v));
function* gf(a: number, b = a + 1) { yield a; yield b; }
console.log([...gf(1)]);
function gen<T>(a: T, b = a, c = [a, b]) { return c; }
console.log(gen(1), gen("a", "b"));
function de({ x, y }: { x: number; y: number }, z = x + y) { return z; }
console.log(de({ x: 1, y: 2 }), de({ x: 1, y: 2 }, 7));
}
{
function de({ x, y }: { x: number; y: number }, z = x + y, w = z * 2) { return z + w; }
console.log(de({ x: 1, y: 2 }), de({ x: 1, y: 2 }, 7), de({ x: 1, y: 2 }, undefined, 1));
const log: string[] = [];
const t = <T,>(n: string, v: T): T => { log.push(n); return v; };
function ord(a = t("a", 1), { p = t("p", 2) }: { p?: number } = {}, b = t("b", 3), c = p + b) { return [a, p, b, c]; }
console.log(ord(), log.splice(0), ord(5, { p: 1 }), log.splice(0), ord(undefined, undefined, 9, 9), log.splice(0));
function clo(a: number, get = () => a, inc = () => { a++; }) { a = a * 10; inc(); return [a, get()]; }
console.log(clo(1), clo(2, () => 7));
function req(a = 1, b = a + 1, c: string) { return a + b + c; }
console.log(req(undefined, undefined, "q"), req(5, undefined, "r"), req(5, 1, "r"));
class K {
  log: string[] = [];
  constructor(a = 1, public b = a + 1, readonly c: string, { d, e = b }: { d: number; e?: number } = { d: 4 }, public f = d + e, public g = () => f + b) { this.log.push(`${a}${b}${c}${d}${e}`); f = 100; }
}
const k = new K(undefined, undefined, "s");
console.log(k.b, k.c, k.f, k.g(), k.log);
console.log(new K(3, 4, "t", { d: 1, e: 2 }, undefined).f);
class S extends K {
  constructor({ q }: { q: string }, n = q.length, readonly z = n * 2) { super(n, z, q); }
}
const s = new S({ q: "abc" });
console.log(s.b, s.c, s.z, s.f, s.log);
class T {
  k = 3;
  m({ a }: { a: number }, b = a + this.k, c = () => a + b + this.k) { a = 100; return c(); }
  static s([p, q]: number[], r = p + q) { return r; }
  *g({ a }: { a: number }, b = a) { yield a; yield b; }
  async y({ a }: { a: number }, b = a) { return a + b; }
}
const tt = new T();
console.log(tt.m({ a: 1 }), tt.m({ a: 1 }, 2), T.s([1, 2]), [...tt.g({ a: 4 })]);
tt.y({ a: 4 }).then((v) => console.log(v));
class T2 extends T { m({ a }: { a: number }, b = a * 2) { return a - b; } }
const t2: T = new T2();
console.log(t2.m({ a: 5 }), t2.m({ a: 5 }, 1));
const ar = ({ a, b: [c] }: { a: string; b: string[] }, d = a + c, e = d.length) => d + e;
console.log(ar({ a: "x", b: ["y"] }), ar({ a: "x", b: ["y"] }, "zzz"));
function gen<T extends { id: number }>({ id }: T, xs: T[] = [], n = id + xs.length) { return n; }
console.log(gen({ id: 4 }), gen({ id: 4 }, [{ id: 1 }]));
const o = { f({ a }: { a: number }, b = a + 1) { return b; }, g: function (a: number, b = a, c = [a, b]) { return c; } };
console.log(o.f({ a: 1 }), o.g(1), o.g(1, 2, []));
function outer(k: number) { const g = (a: number, b = a + k) => a + b; function h(a: number, b = a * k) { return b; } class L { constructor(public a: number, public b = a + k) {} } return [g(1), h(2), new L(3).b, g(1, 1)]; }
console.log(outer(10));
const pass: (a: number) => number = (a, b = a + 1) => a + b;
console.log(pass(2));
console.log([1, 2].map((x, i, arr = [x, i]) => arr.length));
class Late1 {
  constructor(public r: Late2, public s = r.status, public n = r.next(), public m = r.items) {}
}
class Late2 {
  status = 200;
  items = ["a"];
  next() { return this.items.length; }
  get g() { return this.status; }
}
const l1 = new Late1(new Late2());
console.log(l1.s, l1.n, l1.m);
class Late3 {
  x = new Late1(new Late2()).s;
  y = new Late1(new Late2());
  constructor(public z = new Late2().g) {}
}
console.log(new Late3().x, new Late3().y.n, new Late3().z);
class Sub1 extends Late1 {}
console.log(new Sub1(new Late2()).s, new Sub1(new Late2(), 1).s);
class Box<T> {
  constructor(public v: T, public w = v, public list = [v, w]) {}
  m(a: T, b = a) { return [a, b]; }
}
const bx = new Box("q");
console.log(bx.list, bx.m("z"), new Box(1, 2).list, new Box(1, 2).m(3, 4));
interface HasM { m(a: number, b?: number): number }
class IM implements HasM { m(a: number, b = a) { return a + b; } }
const im: HasM = new IM();
console.log(im.m(1), im.m(1, 5));
const bound = new IM().m;
console.log([1, 2].map((x) => bound(x)));
function rest(a: number, b = a, ...r: number[]) { return [a, b, ...r]; }
console.log(rest(1), rest(1, 2, 3), rest(1, undefined, 4));
function self(a: number, b = a > 0 ? a - 1 : 0): number { return b === 0 ? a : self(b); }
console.log(self(3));
}
