export {};

// Assigned.
{
  const real = Math.random;
  Math.random = () => 0.5;
  console.log(Math.random(), Math.floor(Math.random() * 10));
  function roll() { return Math.random(); }
  console.log(roll(), [1, 2].map(() => Math.random()));
  Math.random = real;
  const r = Math.random(); console.log(r >= 0 && r < 1, Math.random === real, Math.random.name, real.name);
  const now = Date.now;
  Date.now = () => 5;
  console.log(Date.now(), (() => Date.now() + 1)());
  Date.now = now; console.log(Date.now() > 1e12, Date.now === now, new Date().getTime() > 1e12);
  const log = console.log;
  const lines: string[] = [];
  console.log = (...a: any[]) => { lines.push(a.join(" ")); };
  console.log("hidden", 1); console.log(2);
  console.log = log;
  console.log(lines, lines.length);
  const st = globalThis.setTimeout;
  (globalThis as any).setTimeout = (f: () => void, ms?: number) => { console.log("mock", ms); f(); return 1; };
  setTimeout(() => console.log("ran"), 1000);
  (globalThis as any).setTimeout = st;
  setTimeout(() => console.log("really"), 1);
  console.log(performance.now() >= 0);
  const pn = performance.now; performance.now = () => 42; console.log(performance.now()); performance.now = pn; console.log(performance.now() !== 42);
}
