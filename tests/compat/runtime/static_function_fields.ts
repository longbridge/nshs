export {};
type T1 = ReturnType<typeof setTimeout>; let t: T1 | undefined; const old = globalThis.setTimeout; type P0 = Parameters<typeof globalThis.parseInt>[0]; const p0: P0 = "4";
(globalThis as any).setTimeout = (f: any) => { f(); return 1 as any; };
t = setTimeout(() => console.log("x", p0), 1); globalThis.setTimeout = old;
type G = typeof globalThis; const gg: G = globalThis; console.log(gg.parseInt("5"), typeof gg.Math);
const h = globalThis as typeof globalThis & { extra?: string }; h.extra = "e"; console.log(h.extra, (globalThis as any).extra);
class S { static h: () => number = () => 1; static n = 0; static cb?: (x: number) => string; static get f() { return (x: number) => x + S.n; } static async run(x: number) { return x; } }
console.log(S.h()); S.h = () => 2; console.log(S.h(), S.f(3)); S.cb = (x) => "c" + x; console.log(S.cb!(4), S.cb?.(5)); const none = (): void => { S.cb = undefined; }; none(); console.log((S as any).cb?.(1));
class T2 extends S { static k = [1, 2]; } console.log(T2.h(), T2.k.length);
const o: any = {}; Object.defineProperty(o, "h", { value: 1 }); o.v = 2; console.log(Object.getOwnPropertyNames(o), Object.getOwnPropertyNames([1, 2]), Object.getOwnPropertyNames({ a: 1, get b() { return 1; } }), Object.getOwnPropertyNames("ab"));
const M2 = Math; const O2 = Object; console.log(M2 === Math, O2 === Object, O2.keys({ a: 1 }).length, M2.max(...[1, 2]));
for (const [k, v] of O2.entries({ a: 1 })) console.log(k, v);
const { floor, PI } = Math; console.log(floor(PI)); const { keys, assign } = Object; console.log(keys({ z: 1 }), assign({}, { y: 1 }));
interface Rng { random(): number; floor(x: number): number } function use(r: Rng) { return r.floor(r.random() * 0.5); } console.log(use(Math));
const pick: Pick<typeof Math, "random"> = Math; const r0 = Math.random; Math.random = () => 0.75; console.log(pick.random()); Math.random = r0;
