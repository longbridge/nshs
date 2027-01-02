// nsh-core/nshs#61
type Step = { x: number } | { y: number } | { scale: number };
const steps = (n: number) => [{ x: n }, { y: n }, { scale: 2 }];
const transform: string | Step[] = steps(1);
console.log(JSON.stringify(transform));
export {};

const ret = (): Step[] => steps(1);
const on = (b: boolean) => b;
const nm = (q: Step) => ("x" in q ? `x${q.x}` : "y" in q ? `y${q.y}` : `s${q.scale}`);
const given: { transform?: string | Step[] } = { transform: on(true) ? steps(3) : undefined };
console.log(ret().map(nm).join(), (given.transform as Step[]).map(nm).join());
const fixed: readonly Step[] = steps(8);
const either: Step[] = on(true) ? [] : steps(1);
let later: Step[];
later = steps(5);
console.log(fixed.length, either.length, later.map(nm).join());
function local(v: string | Step[]): string {
  const own: Step[] = steps(6);
  return typeof v === "string" ? v : [...v, ...own].map(nm).join();
}
console.log(local(steps(4)), local(on(false) ? steps(4) : "none"));
const wide = (n: number) => [{ x: n, w: 1 }, { y: n }];
const parts: ({ x: number; w?: number } | { y: number })[] = wide(2);
console.log(parts.map((p) => ("x" in p ? p.x + (p.w ?? 0) : p.y)).join());
const made = steps(1);
made.push({ x: 9 });
console.log(made.length, made[3].x);
