// Arguments that are `any` values, or hold them, of overloaded functions.
function f(x: number): string; function f(x: string): string; function f(x: any): any { return typeof x; }
function g(x: number): string; function g(x: unknown): string; function g(x: any): any { return "g" + typeof x; }
function h(x: string): string; function h(x: any): string; function h(x: any): any { return "h" + typeof x; }
const n: any = 1, s: any = "s", o: any = { a: 1 };
console.log(f(n), f(s)); console.log(g(n), g(s), g(o)); console.log(h(n), h(s), h(o));
console.log(f(o));
class C {
  m(x: number): string; m(x: string): string; m(x: any): any { return "m" + typeof x; }
  q(f: () => number): string; q(f: () => string): string; q(f: () => any): any { return "q" + typeof f(); }
  static st(x: number): string; static st(x: string): string; static st(x: any): any { return "st" + typeof x; }
  constructor(x: number); constructor(x: string); constructor(public x: any) {}
}
const c = new C(s); console.log(c.x, c.m(s), c.m(o), c.q(() => s), C.st(s));
function cb(f: () => number): string; function cb(f: () => string): string; function cb(f: () => any): any { return typeof f(); }
console.log(cb(() => s), cb(() => n), cb(() => { if (n) return s; return 1; }));
function cu(f: () => number): string; function cu(f: () => unknown): string; function cu(f: () => any): any { return typeof f(); }
console.log(cu(() => s), cu(() => n));
interface I { k(x: number): string; k(x: string): string }
const i: I = { k(x: any): any { return "k" + typeof x; } };
console.log(i.k(s), i.k(n));
type F = { (x: number): string; (x: string): string };
const ff: F = (x: any): any => "ff" + typeof x; console.log(ff(s));
function loc() { function l(x: number): string; function l(x: string): string; function l(x: any): any { return "l" + typeof x; } return l(s); }
console.log(loc());
function gen<T>(x: T[]): string; function gen<T>(x: Map<string, T>): string; function gen(x: any): any { return Array.isArray(x) ? "arr" : "map"; }
console.log(gen(o), gen(new Map() as any), gen([] as any));
function opt(x: number, y: string): string; function opt(x: any, y?: any): string { return typeof x + typeof y; }
console.log(opt(s, n));
