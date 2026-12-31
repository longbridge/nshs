// Variables assigned in an operand that is evaluated only sometimes: their type is either afterwards.
{
  class N { v = 1; next: N | null = null; f(x: number) { return x; } }
  function t(flag: boolean, first: N | null, d: N | null) {
    let n = first;
    if (n === null) return;
    flag && (n = null);
    console.log(n === null, n?.v, n ? "yes" : "no");
    n = d;
    if (n === null) return;
    n?.f((n = null, 1));
    console.log(n === null, n ? "yes" : "no", typeof n);
    let k: number | string = 1 as number | string;
    if (typeof k === "number") { flag ? (k = "s") : 0; console.log(typeof k, k); }
    k = 5;
    flag && (k = "u");
    console.log(typeof k, k);
    let z: number | undefined = 5;
    d?.next?.f((z = undefined, 1));
    console.log(z, z === undefined);
    z = 5; const q = first?.f((z = undefined, 1)) ?? 7;
    console.log(z, z === undefined, q);
  }
  t(true, new N(), new N()); t(false, new N(), new N());
  const nn = new N(); nn.next = new N(); t(true, nn, nn);
}
{
  function t(flag: boolean) {
    let k: number | string = 5;
    flag || (k = "a"); console.log(typeof k, k);
    k = 5; const z = flag ? (k = "t", 1) : 2; console.log(typeof k, k, z);
    k = 5; const y = flag ? 1 : (k = "f", 2); console.log(typeof k, k, y);
    k = 5; const u: number | undefined = flag ? 1 : undefined; const w = u ?? (k = "n", 2); console.log(typeof k, k, w);
    k = 5; if (flag && (k = "if")) console.log(typeof k, k); console.log(typeof k, k);
    k = 5; let q: number | undefined = u; q ??= (k = "q", 3); console.log(typeof k, k, q);
    k = 5; let b = flag; b ||= (k = "o") === "o"; console.log(typeof k, k, b);
    k = 5; b &&= (k = "an") === ("x" as string); console.log(typeof k, k, b);
    k = 5; const { d = (k = "d", 1) } = flag ? { d: 4 } : {} as { d?: number }; console.log(typeof k, k, d);
    k = 5; const [e = (k = "e", 1)] = (flag ? [1] : []) as number[]; console.log(typeof k, k, e);
    let c: number | string = flag ? 1 : "x"; flag ? (c = "both") : (c = 7); console.log(typeof c, c);
    if (typeof c === "string") { const l = c.length; console.log(l); }
    k = 5; switch (true) { case flag: k = "sw"; } console.log(typeof k, k);
    k = 5; try { if (flag) { k = "tr"; throw 1; } } catch { console.log(typeof k, k); } console.log(typeof k, k);
    k = 5; for (let i = 0; i < 2; i++) { console.log(typeof k, k); if (flag) k = "l" + i; }
    k = 5; const fn = (x: number = (k = "pd", 1)) => x; fn(flag ? 1 : undefined); console.log(typeof k, k);
    while (flag && typeof k === "number" && (k = "wh")) { } console.log(typeof k, k);
  }
  t(true); t(false);
}
