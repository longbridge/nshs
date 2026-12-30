// Arguments before a spread one are evaluated first, and tuples of spreads.

// Wrapper any rest cast to A.
{
  const w = <A extends any[], R>(f: (...a: A) => R) => (...a: any[]) => f(...(a as A)); console.log(w((a: number) => a + 1)(1));
}

// Wrapper typed rest.
{
  const w = <A extends any[], R>(f: (...a: A) => R) => (...a: A) => f(...a); console.log(w((a: number, b: string) => a + b)(1, "x"));
}

// Wrapper unknown rest cast.
{
  const w = <A extends unknown[], R>(f: (...a: A) => R) => (...a: unknown[]) => f(...(a as A)); console.log(w((a: number, b: number = 2) => a + b)(1));
}

// Any spread to fixed params.
{
  const f = (a: number, b: string) => a + b; const xs: any = [1, "b"]; console.log(f(...(xs as [number, string])));
}

// Any[] as tuple.
{
  const xs: any[] = [1, "b"]; const [a, b] = xs as [number, string]; console.log(a, b); const t = xs as [number, string]; console.log(t[0] + 1, t.length, t);
}

// Parameters cast.
{
  function g(a: number, b: string) { return b + a; } const call = (...a: unknown[]) => g(...(a as Parameters<typeof g>)); console.log(call(1, "z"));
}

// Debounce wrapper.
{
  function deb<T extends (...a: any[]) => any>(fn: T) { return (...args: Parameters<T>): ReturnType<T> => fn(...args); } console.log(deb((a: number, b: number) => a * b)(3, 4));
}

// Wrapper more args.
{
  const w = <A extends any[], R>(f: (...a: A) => R) => (...a: any[]) => f(...(a as A)); console.log(w((a: number, b?: string, ...c: number[]) => [a, b, c])(1, "q", 3, 4)); console.log(w(() => 5)(1, 2));
}

// Order with spreads.
{
  const log: string[] = []; const f = (...a: any[]) => a.length; const g = (s: string) => { log.push(s); return [s]; }; f(g("a"), ...g("b"), g("c"), ...g("d")); console.log(log);
}

// Order in fixed.
{
  const log: string[] = []; const g = (s: string) => { log.push(s); return s; }; function h(a: string, b: string, c: string) { return a + b + c; } const t = (s: string): [string, string] => { log.push(s); return [s, s]; }; console.log(h(g("a"), ...t("b")), log); console.log(Math.max(g("1").length, ...t("2").map((x) => x.length), g("3").length), log);
}

// Order method and new.
{
  const log: string[] = []; const g = (s: string) => { log.push(s); return [s]; }; class C { n: number; constructor(...a: any[]) { this.n = a.length; } m(...a: any[]) { return a.length; } } const c = new C(g("a"), ...g("b"), g("c")); c.m({ k: g("d") }, ...g("e")); const o: any = c; o.m(g("f"), ...g("g"), () => g("no")); [1].push(g("h").length, ...g("i").map((s) => s.length)); console.log(log);
}

// Short array to optional tuple.
{
  const a: number[] = [1]; const [x, y] = a as [number, number?]; console.log(x, y); const b = a as [number, (number | undefined)?]; console.log(b[1]);
}
