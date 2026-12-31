// Functions in arrays whose parameters a call that is being inferred gives.
interface Tab { label: string; actions: ((e: { x: number }) => void)[] }
function pick<T>(items: T[], view: (t: T) => { on: ((v: T) => void)[] }): void { for (const i of items) for (const f of view(i).on) f(i); }
pick([1, 2], (n) => ({ on: [(v) => console.log(v + n)] }));
function show<T>(of: { items: T[]; tabs: (t: T) => Tab[] }): void { for (const i of of.items) for (const t of of.tabs(i)) for (const f of t.actions) f({ x: 5 }); }
show({ items: ["a"], tabs: (s) => [{ label: s, actions: [(e) => console.log(s, e.x)] }] });
show({ items: [1], tabs: (n) => { const row = { label: "r", actions: [(e: { x: number }) => console.log(n + e.x)] }; return [row]; } });
function sets<T>(x: { fs: ((t: T) => void)[]; of: T }): void { for (const f of x.fs) f(x.of); }
sets({ of: 4, fs: [(t) => console.log("set", t)] });
