// Functions of which some have no result: the result of the others is kept.
{
  const f: (() => void) | (() => number) = Math.random() >= 0 ? () => 1 : () => {};
  console.log(f());
  const t = [() => 1, () => {}, () => "s"]; for (const x of t) console.log(x());
  const u: Record<string, (() => void) | ((n?: number) => number)> = { a: () => {}, b: (n = 4) => n }; for (const k in u) { const r = u[k](); console.log(k, r); }
}
{
  const f: (() => void) | (() => number) = () => 1; console.log(f());
  const f2: (() => void) | (() => string) = Math.random() >= 0 ? () => "a" : () => {}; console.log(f2());
  let f3: (() => void) | (() => number); f3 = () => 3; console.log(f3());
  function call(g: (() => void) | (() => number)) { return g(); } console.log(call(() => 4), call(() => {}));
  class K { cb: (() => void) | (() => number) = () => 5; } console.log(new K().cb());
  const g4: (() => void) | (() => Promise<number>) = async () => 6; const r = g4(); console.log(r instanceof Promise);
  function named(): number { return 7; } console.log(call(named));
}
{
  type F = (() => void) | (() => number);
  const fs: F[] = [() => 1, () => {}, () => { return 3; }]; console.log(fs.map((f) => f()));
  const cbs: Record<string, (() => void) | ((x: number) => string)> = { a: () => {}, b: (x) => "s" + x };
  for (const k of Object.keys(cbs)) console.log(k, cbs[k](5));
  const o: { m: (() => void) | (() => boolean) } = { m: () => true }; console.log(o.m(), o.m.call(null), o.m.apply(null), o.m.bind(null)());
  const opt: { m?: (() => void) | (() => number) } = {}; console.log(opt.m?.()); opt.m = () => 7; console.log(opt.m?.()); 
  function eff(f: () => void | (() => void)) { const c = f(); return typeof c === "function"; } console.log(eff(() => () => {}), eff(() => {}));
  const later = Math.random() >= 0 ? async () => 1 : () => {}; console.log((later() as unknown) instanceof Promise);
  function run(f: F) { f(); const r = f(); if (r) console.log("got", r); return r; } console.log(run(() => 2), run(() => {}));
  class A { go(): void {} } class B { go(): number { return 5; } } function go(x: A | B) { return x.go(); } console.log(go(new A()), go(new B()));
}
{
  const o = { a: () => {}, b: () => 1 };
  console.log(Object.entries(o).length);
  for (const [k, f] of Object.entries(o)) console.log(k, f());
}
{
  const o = { a: (x: number) => x + 1, b: (s: string) => s + "!", c: 5 };
  for (const v of Object.values(o)) console.log(typeof v);
}
