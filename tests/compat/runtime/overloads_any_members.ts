// Overloads of methods, constructors and function types, with `any` values.
const a: any = "s", n: any = 3, xs: any = [1, 2], fs: any[] = ["p", "q"], fa = (): any => "r", pa: Promise<any> = Promise.resolve(1);
function f1(x: number[]): string; function f1(x: unknown[]): string; function f1(x: unknown): string { return JSON.stringify(x); }
function f2(x: number[]): string; function f2(x: string[]): string; function f2(x: any): string { return typeof x[0]; }
function f3(x: { v: number }): string; function f3(x: { v: string }): string; function f3(x: any): string { return typeof x.v; }
function f4(x: () => number): string; function f4(x: () => string): string; function f4(x: any): string { return typeof x(); }
function f5(x: Promise<number>): string; function f5(x: Promise<string>): string; function f5(x: any): string { return String(x instanceof Promise); }
function f6(...x: number[]): string; function f6(...x: string[]): string; function f6(...x: any[]): string { return x.map((y) => typeof y).join(); }
function f7(x: number | undefined, y?: string): string; function f7(x: string | null): string; function f7(x: any, y?: any): string { return typeof x + typeof y; }
function f8(k: "a", v: number): string; function f8(k: "b", v: string): string; function f8(k: string, v: any): string { return k + typeof v; }
function f9<T>(x: T[], f: (t: T) => boolean): T[]; function f9<T>(x: T, f: (t: T) => boolean): T; function f9(x: any, f: any): any { return Array.isArray(x) ? x.filter(f) : f(x); }
function g1(f: () => boolean): string; function g1(f: () => string): string; function g1(f: () => any): string { return typeof f(); }
function g2(f: (x: string) => void): string; function g2(f: () => number): string; function g2(f: any): string { return String(f("k")); }
function g3(f: () => () => number): string; function g3(f: () => () => string): string; function g3(f: any): string { return typeof f()(); }
function g4(x: Map<string, number>): string; function g4(x: Map<string, string>): string; function g4(x: Map<string, any>): string { return typeof x.get("a"); }
function g5(x: Date): string; function g5(x: string | number): string; function g5(x: any): string { return typeof x; }
function g6(x: [number, string]): string; function g6(x: [string, string]): string; function g6(x: any): string { return typeof x[0]; }
console.log(f1([a, 1]), f1(xs), f1(fs), f2(xs), f2([a]));
console.log(f3({ v: a }), f3({ v: n }), f3({ v: a } as { v: any }));
console.log(f4(fa), f4(() => a), f4(function () { return n; }), f5(pa), f5(a.x ?? pa));
console.log(f6(a, a), f6(...fs), f6(n, a), f7(a), f7(n, a), f7(a, a), f8("b", n), f8("a", a));
console.log(f9(xs, (t) => true), f9(n, (t: any) => t > 1), f9(fs, (t) => t === "p"));
console.log(g1(() => a), g1(() => { if (n) return n; return true; }), g1(() => n && a), g1(() => n || 1), g1(() => !a), g2(() => a), g3(() => () => a));
console.log(g4(new Map([["a", a]])), g4(new Map<string, any>([["a", n]])), g5(a), g5(n), g6([a, a]), g6([n, "x"]));
console.log(g5(new Date(0) as any), g5(JSON.parse("5")), f4(() => JSON.parse('"x"')), f2(JSON.parse('["x"]')));
function ov(x: number): number; function ov(x: string): number; function ov(x: any): number { return x.length ?? x; }
console.log(ov(a) + 1, ov(n) + 1, [a, n].map((x) => ov(x)), [a, n].map(ov as (x: any) => number));
class Q { constructor(x: number); constructor(x: string); constructor(readonly x: any) { } }
console.log(new Q(a).x, new Q(n).x, new Q(a).x.length);
