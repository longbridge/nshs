const totals: { life?: number; shield?: number } = { life: 4 };
const show = (n: number): string => n.toFixed(1);
for (const key of ["life", "shield"] as const) {
  if (totals[key] !== undefined) console.log(key, show(totals[key]));
}

interface Options {
  duration?: number;
  maxDuration?: number;
  enabled: boolean;
  [name: string]: number | boolean | undefined;
}
function send(options: Options, key: "duration" | "maxDuration"): string {
  if (options[key] === undefined) return "missing";
  options.enabled = true;
  return show(options[key]);
}
console.log(send({ enabled: false, maxDuration: 0 }, "maxDuration"));
console.log(send({ enabled: true }, "duration"));

function read(key: 0 | 1) {
  const pair: { 0?: number; 1?: number } = { 1: 8 };
  return () => pair[key] == null ? "-" : show(pair[key]);
}
console.log(read(0)(), read(1)());

const mixed: { count?: number; label?: string } = { count: 2, label: "ready" };
for (const key of ["count", "label"] as const) {
  if (typeof mixed[key] === "number") console.log(show(mixed[key]));
  else if (mixed[key] !== undefined) console.log(mixed[key].toUpperCase());
}
