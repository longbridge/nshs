// `==` converts its operands, and `bigint`s are equal by value.

// Any.
{
  const a: any = "10", b: any = 0, n: any = null, u: any = undefined, t: any = true, o: any = {}, l: any = [1]; console.log(a == 10, a == "10", b == "", b == "0", b == false, n == u, n == 0, n == false, t == 1, t == "1", o == "[object Object]", l == 1, l == "1", o == o, a != 10);
}

// Union.
{
  const v = "5" as string | number; console.log(v == 5, v != 5, v == "5"); const w = (true as boolean | string); console.log(w == "true", w == "1");
}

// ValueOf.
{
  const x = { valueOf: () => 3 } as any; console.log(x == 3, x == "3", x != 4); const d: any = new Date(5); console.log(d == 5, d == String(d));
}

// Bigint.
{
  const g: any = 10n; console.log(g == 10, g == "10", g == "x", g == true, g == 10n, 1n == (1 as any), g == 10.5);
}

// Narrowing.
{
  function f(x: string | number) { if (x == 5) { return typeof x; } return "no"; } console.log(f("5"), f(5), f(6));
}

// Switch and select value.
{
  const sel = { value: "3" as any }; const items = [{ id: 1 }, { id: 3 }]; console.log(items.find((i) => i.id == sel.value));
}

// Nullable.
{
  let p: string | null = null as string | null; let q: string | undefined; console.log(p == q, p == "a", q == undefined); const e: number | null = 1 as number | null; console.log(e == 1, e == null);
}

// Symbol and function.
{
  const s: any = Symbol("a"); const fn: any = () => 1; console.log(s == s, s == "a", fn == fn, fn == 1);
}

// Enum.
{
  enum E { A, B } const z: any = "1"; console.log(z == E.B, E.B == z); enum T { A = "a" } console.log((T.A as any) == "a");
}

// In declared.
{
  interface Cfg { a: string; b: number[] } const c = JSON.parse('{"a":"x"}') as Cfg; console.log("b" in c, "a" in c, c); type U = { k: 1; v: number } | { k: 2; v: string }; const y = JSON.parse('{"k":1}') as U; console.log("v" in y, "k" in y);
}

// Bigint in any.
{
  const a: any = 10n, b: any = 10n; console.log(a === b, a !== b, a === 10n, [a].includes(b), [a].indexOf(b), new Set([a, b]).size, new Map([[a, 1]]).get(b), Object.is(a, b)); const l: (bigint | string)[] = [1n, "a"]; console.log(l.includes(1n), l.indexOf(1n)); switch (a) { case 10n: console.log("ten"); break; default: console.log("no"); }
}

// Bigint union.
{
  const x = 5n as bigint | number; const y = 5n as bigint | number; console.log(x === y, x === 5n, x == 5, x < 6); interface O { v: bigint | null } const p: O = { v: 3n }, q: O = { v: 3n }; console.log(p.v === q.v);
}

// Any bigint arithmetic.
{
  const a: any = 10n, b: any = 3n; console.log(a + b, a > b, a > 5, a < 5, `${a}`, a + "x", typeof (a + b), Number(a) + 1); let c: any = 1n; c = c + b; console.log(c);
}

// Bigint reduce any.
{
  const l: any[] = [1n, 2n]; console.log(l.reduce((x, y) => x + y, 0n));
}
