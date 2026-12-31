// `x.constructor` is the class itself, whatever compares or keeps it.
class K { static n = 0; static make() { return new this(); } v = 1; m() { return this.v; } }
abstract class Q { static kind = "q"; } class R extends Q { static own = 5; constructor(public a = 7) { super(); } }
const x: any = new R(9); const C = x.constructor; const y = new C(); console.log(y.a, C.own, C.name, y instanceof R, x.constructor === y.constructor, y.constructor === C);
const k: any = new K(); k.constructor.n = 4; console.log(K.n, k.constructor.n, new k.constructor().m(), typeof k.constructor, typeof k.constructor.prototype);
function clone<T extends object>(o: T): T { const c = new (o as any).constructor(); return Object.assign(c, o); } const z = clone(new K()); console.log(z instanceof K, z.v);
class G<T> { constructor(public t: T) {} } const g: any = new G(1); console.log(g.constructor === G, new G("s").constructor === g.constructor, g.constructor.name);
function mk() { class In { q = 1; } return new In(); } const i: any = mk(); console.log(i.constructor.name, i.constructor === (mk() as any).constructor ? "?" : "?");
const plain: any = { a: 1 }; console.log(plain.constructor.name, plain.constructor === Object, ({ constructor: 5 } as any).constructor, [].constructor === Array, "s".constructor === String);
console.log(Object.getPrototypeOf(x) === C.prototype, Object.getPrototypeOf(x) === R.prototype, C.prototype.constructor === C, Object.create(C.prototype) instanceof R);
{
  class K { v = 1; hi() { return "k"; } static tag = "T"; } class L extends K {}
  const l = new L(); const any: any = l;
  const reg = new Map<any, string>([[K, "k"], [L, "l"]]); console.log(reg.get(any.constructor), reg.has(any.constructor));
  console.log(any.constructor.name, any.constructor.tag, any.constructor.prototype === L.prototype);
}
{
  class K { v = 1; hi() { return "k"; } static tag = "T"; } 
  const c: any = K; console.log(c.prototype === K.prototype, c.name, typeof c.prototype, Object.getPrototypeOf(new K()) === c.prototype, Object.getPrototypeOf(new K()).constructor === K);
  const seen = new Set<unknown>(); seen.add(new K().constructor); seen.add(new K().constructor); seen.add(K); console.log(seen.size);
  switch (new K().constructor as any) { case K: console.log("K"); break; default: console.log("other"); }
  console.log([K].includes(new K().constructor as any), [K, Map].indexOf(new Map().constructor as any));
}
{
  const A: any = Array, O: any = Object, N: any = Number, St: any = String, M: any = Map, B: any = Boolean, D: any = Date, E: any = Error, S: any = Symbol, P: any = Promise, R: any = RegExp;
  console.log(A === (Array as any), M === (Map as any));
  const vals: any[] = [[], {}, 1, "s", new Map(), true, new Date(), new Error("x"), Symbol("q"), Promise.resolve(1), /x/, new TypeError("t")]; const cs = [A, O, N, St, M, B, D, E, S, P, R, TypeError as any];
  console.log(vals.map((v, i) => v.constructor === cs[i]).join());
  const by = new Map<any, string>([[Array, "array"], [Object, "object"], [Number, "number"], [String, "string"], [Map, "map"], [Date, "date"], [Boolean, "bool"]]); console.log(vals.map((v) => by.get(v.constructor)).join());
}
{
  const b: any = Boolean; const c: any = Boolean; console.log(b === c, b.name, typeof b, b(1), [0, 1].map(Boolean), (true as any).constructor === b, (true as any).constructor === Boolean, new Map<any, number>([[Boolean, 1]]).get((false as any).constructor));
}
{
  { class K { v = 1; } const k: any = new K(); const c: any = K; console.log(k.constructor === c, k.constructor.name, c.name); }
  { class S1 { static t = 1; v = 1; } const k: any = new S1(); const c: any = S1; console.log(k.constructor === c, k.constructor.t); }
  { class K { v = 1; } class L extends K {} const k: any = new L(); const c: any = L; console.log(k.constructor === c); }
}
{
  function make(tag: string) { class In { static made = 0; own = tag; constructor() { In.made++; } again(): any { const C = (this as any).constructor; return new C(); } } return new In(); }
  const a: any = make("a"), b: any = make("b"); console.log(a.again().own, b.again().own, a.constructor.name, b.constructor.made, a.constructor === a.again().constructor);
}
{
  class K { v = 1; } class L extends K {} const k: any = new K(); const C: any = K; const l = new L();
  console.log(k.constructor === C, k.constructor.name, k.constructor === L, C === k.constructor, k.constructor !== C, k.constructor == C);
  function is(x: object, c: new () => object) { return x.constructor === c; } console.log(is(l, L), is(l, K), is(new K(), K), is([], Array as any), is(new Map(), Map as any), is({}, Object as any));
  const reg = new Map<unknown, string>([[K, "k"], [L, "l"]]); console.log(reg.get(K), reg.get(L)); for (const [c, n] of reg) if (l.constructor === c) console.log(n);
  console.log(l.constructor === l.constructor, l.constructor === new L().constructor, (l as any).constructor === K); const x: any = { constructor: C }; console.log(x.constructor === C, x.constructor === K);
}
