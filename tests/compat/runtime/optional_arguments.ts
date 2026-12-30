// The arguments a function gets as a tuple are those it is called with:
// optional ones left out are none of its elements.
type Log = (msg: string, meta?: object) => string; const l: Log = (...args) => args.length + JSON.stringify(args); console.log(l("a"), l("a", { x: 1 }));
function wrap<A extends unknown[], R>(f: (...a: A) => R) { return (...a: A) => { console.log("call", a.length, a); return f(...a); }; }
const w = wrap((x: number, y?: string) => x + (y ?? "")); console.log(w(1), w(1, "q"));
function named(x: number, y = 2) { return x + y; } const w2 = wrap(named); console.log(w2(1), w2(1, 5)); type P = Parameters<typeof named>; const ps: P = [1]; console.log(ps.length, named(...ps));
type LP = Parameters<Log>; const lp: LP = ["m"]; console.log(lp, l(...lp));
class S { calls: unknown[][] = []; spy<A extends any[], R>(f: (...a: A) => R) { return (...a: A): R => { this.calls.push(a); return f(...a); }; } } const s = new S(); const g = s.spy((a: string, b?: number, c?: boolean) => a); g("x"); g("y", 1); g("z", 1, true); console.log(s.calls);
const deb = <F extends (...a: any[]) => void>(f: F) => (...a: Parameters<F>) => { console.log(a.length); f(...a); }; deb((x: string, o?: number) => console.log(x, o))("k"); 
const cb: (v: number | undefined) => void = (...a) => console.log(a.length, a); cb(undefined); cb(1);
const h: (e: string | undefined, r?: number) => void = (...a) => console.log(a.length); h(undefined); h("a", 2);
function app<A extends unknown[]>(f: (...a: A) => void, ...a: A) { f(...a); console.log(a.length); } app((x: number, y?: number) => console.log(x, y), 1); app((x: number, y?: number) => console.log(x, y), 1, 2);
