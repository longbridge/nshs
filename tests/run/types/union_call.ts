// Calling a value of several function types; `any` as a recursive union with functions.
interface Ref { id: number; focus(): void }
type El = Ref | Els | (() => El) | string | number | boolean | null | undefined;
interface Els extends Array<El> {}
type Fb = El | ((error: unknown, reset: () => void) => El);
function show(p: { fallback: Fb }, e: Error): El {
  const f = p.fallback;
  if (typeof f !== "function") return f;
  return f(e, () => console.log("reset"));
}
const e = new Error("x");
console.log(show({ fallback: "s" }, e));
console.log(show({ fallback: (e) => (e as Error).message }, e));
console.log(show({ fallback: () => "none" }, e));
console.log(show({ fallback: (e, reset) => { reset(); return "both"; } }, e));
type Mixed = ((n: number) => string) | ((n: number, s: string) => number) | (() => boolean);
const fs: Mixed[] = [(n: number) => `one ${n}`, (n: number, s: string) => n + s.length, () => true];
for (const f of fs) console.log(f(4, "abc"));
type V = (() => void) | ((n: number) => void);
const v: V = (n) => console.log("v", n);
v(3);
const names: string[] = [];
type Cb = ((s: string) => void) | ((s: string) => number);
const cb = names.length >= 0 ? ((s: string) => names.push(s)) as Cb : null;
if (cb !== null) cb("a");
console.log(names.length);

// `any` as the recursive type: its arrays as they are.
class N implements Ref { id = 3; focus(): void {} }
function any(x: any): El { return x; }
const list: El[] = [new N(), "x", (): El => 5];
const got = any(list);
if (Array.isArray(got)) {
  const g = got[2];
  if (typeof g === "function") console.log(got.length, g());
}
const made = any(() => "made");
if (typeof made === "function") console.log(made());
