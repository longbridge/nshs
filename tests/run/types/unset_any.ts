// `any` and `unknown` variables start as `undefined`, and may be read.
let x: any;
let y: unknown;
console.log(x, y, typeof x);
function f(fail: boolean): string {
  let e: any;
  try { if (fail) throw new Error("no"); e = 1; } catch {}
  return String(e);
}
console.log(f(true), f(false));
