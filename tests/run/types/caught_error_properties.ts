// What a `catch` caught read as an object with properties `Error` does not
// declare, `as never`, and read-only arrays in `JSON.parse<T>`.
function f(n: number): void {
  const e = new Error("no " + n);
  const a: any = e;
  if (n > 0) a.code = n > 1 ? 5 : "ERR";
  throw e;
}
for (const n of [1, 2, 0]) {
  try { f(n); } catch (e) {
    try { console.log((e as { code: string }).code); } catch (x) { console.log(String(x)); }
    const { message, code } = e as { message: string; code?: unknown };
    console.log(message, code);
  }
}
function take(s: string): number { return s.length; }
try { console.log(take("abc" as never)); console.log(take(5 as never)); } catch (x) { console.log(String(x)); }
interface A { readonly tags: readonly string[]; pair: readonly [string, number] }
const v = JSON.parse<A>('{"tags":["a","b"],"pair":["x",1]}');
console.log(v.tags.join(), v.pair[0], v.pair[1]);
console.log([1, "", "x", null, undefined, 0].filter(Boolean).join("|"));
console.log(["a", "", "b"].filter(Boolean).length, [0, 1, 2].map(Boolean).join());
try { throw new Error("x"); } catch (e) {
  try { console.log((e as { code: string }).code.length); } catch (x) { console.log(String(x)); }
  try { console.log((e as { n: number }).n + 1); } catch (x) { console.log(String(x)); }
}
console.log(5 as unknown, typeof (true as any));
