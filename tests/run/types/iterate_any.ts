// Values that are `any` iterated over: each value when it is asked for, and no more.
{
  let i = 0; const src = { *[Symbol.iterator]() { try { while (i < 5) { i++; yield i; } } finally { console.log("closed"); } } }; const a: any = src;
  for (const x of a) { if (x === 2) break; } console.log(i);
  const endless: any = { *[Symbol.iterator]() { let n = 0; while (true) yield n++; } };
  for (const x of endless) { if (x > 3) { console.log(x); break; } }
  const arr: any = [1, 2]; for (const x of arr) { if (arr.length < 5) arr.push(x * 10); } console.log(arr);
  for (const [k, v] of new Map([["a", 1]]) as any) console.log(k, v);
  for (const c of "h€😀" as any) console.log(c);
  const u8: any = new Uint8Array([7, 8]); for (const x of u8) console.log(x);
  outer: for (const x of [1, 2, 3] as any) { for (const y of [1, 2] as any) { if (y === 2) continue outer; if (x === 3) break outer; console.log(x, y); } }
  function f(xs: any) { for (const x of xs) if (x > 1) return x; return -1; } console.log(f([1, 2, 3]), f(new Set([0])));
  try { for (const x of { length: 1 } as any) console.log(x); } catch (e) { console.log((e as Error).name); }
  try { for (const x of 5 as any) console.log(x); } catch (e) { console.log((e as Error).name); }
  try { for (const x of a) { throw new Error("in " + x); } } catch (e) { console.log((e as Error).message, i); }
  async function g(xs: any) { let s = 0; for (const x of xs) { s += await x; } return s; } console.log(await g([1, Promise.resolve(2)]));
  let sum = 0; const fns: (() => number)[] = []; for (const x of [1, 2] as any) { fns.push(() => x); sum += x; } console.log(sum, fns.map((h) => h()));
  let last: any; for (last of [4, 5] as any); console.log(last);
}
{
  const l: any = { length: 2, 0: "a", 1: "b" }; console.log(Array.from(l), Array.from(l, (x: any, i) => x + i), Array.from(new Set([1]) as any), Array.from("ab" as any));
  const [p, q] = new Set([1, 2]) as any; console.log(p, q); const e: any = { *[Symbol.iterator]() { let n = 0; while (true) yield n++; } }; const [a, b] = e; console.log(a, b);
  console.log([...(new Map([[1, 2]]) as any)], Math.max(...(new Set([3, 9]) as any)));
  const [m, n2] = [1] as any; console.log(m, n2); const [r1, ...rs] = new Set([1, 2, 3]) as any; console.log(r1, rs); let y: any, z: any; [y, z = 5] = "a" as any; console.log(y, z);
  const [[k1, v1]] = new Map([["k", 1]]) as any; console.log(k1, v1); function ff([a, , c]: any) { return [a, c]; } console.log(ff([1, 2, 3, 4])); const [] = [1] as any;
}
{
  const s: any = new Set([3, 9]);
  console.log(Math.max(...s)); function r(...xs: number[]) { return xs.length; } console.log(r(...s), r(1, ...s));
  function two(a: number, b: number) { return a - b; } console.log((two as any)(...s));
  const t = two as (...xs: any[]) => number; console.log(t(...s)); const an: any = two; console.log(an(...s), an(...[5, 1])); console.log(String.fromCharCode(...(new Uint8Array([72, 105]) as any)));
  class P { xs: number[]; constructor(...xs: number[]) { this.xs = xs; } } console.log(new P(...s).xs, ["z"]);
  const o: any = { m(...x: any[]) { return x; } }; console.log(o.m(...s), o.m(0, ...s, 4)); const arr: number[] = []; arr.push(...s); console.log(arr);
}
