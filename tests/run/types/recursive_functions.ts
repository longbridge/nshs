// Function and tuple types that refer to themselves; functions that call each other.
type F = (n: number) => F | null; const f: F = (n) => n > 0 ? f : null; console.log(f(1) === f, f(0));
type T = [number, T | null]; const t: T = [1, [2, null]]; console.log(t[1]![0]);
type State = (c: string) => State | undefined;
const start: State = (c) => c === "a" ? inA : start;
const inA: State = (c) => c === "b" ? undefined : inA;
let s: State | undefined = start; let n = 0; for (const c of "xxaccb") { s = s?.(c); n++; if (!s) break; } console.log(n, s);
type Lst<A> = [A, Lst<A>] | null; const l: Lst<string> = ["a", ["b", null]]; function len<A>(l: Lst<A>): number { return l === null ? 0 : 1 + len(l[1]); } console.log(len(l));
type Thunk<T> = () => T | Thunk<T>; function tramp<T>(t: Thunk<T>): T { let r: T | Thunk<T> = t; while (typeof r === "function") r = (r as Thunk<T>)(); return r as T; }
const even = (n: number): boolean | Thunk<boolean> => n === 0 ? true : () => odd(n - 1); const odd = (n: number): boolean | Thunk<boolean> => n === 0 ? false : () => even(n - 1);
console.log(tramp<boolean>(() => even(1001)));
type Mw = (ctx: { n: number }, next: Mw | null) => number; const mw: Mw = (c, nx) => nx ? nx(c, null) + 1 : c.n; console.log(mw({ n: 4 }, mw));
const evenN = (n: number): boolean => n === 0 ? true : oddN(n - 1); const oddN = (n: number): boolean => n === 0 ? false : evenN(n - 1);
console.log(evenN(10));
