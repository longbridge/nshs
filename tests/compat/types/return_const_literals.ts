// nsh-core/nshs#49
const status = (n: number) => {
  if (n === 0) return { text: "on", tone: "primary" as const };
  if (n === 1) return { text: "off", tone: "muted" as const };
  return { text: "failed", tone: "warning" as const };
};
const use = (tone: "primary" | "muted" | "warning"): string => tone;
console.log([0, 1, 2].map((n) => use(status(n).tone)).join());

type Part = `${number}%`;
const part = (n: number): Part => `${n}%`;
const size = (n: number) => {
  if (!n) return { width: "100%" as const };
  return { width: part(n) };
};
console.log(size(0).width, size(50).width);
export {};

const result = (n: number) => {
  if (n < 0) return { ok: false as const, value: "negative" };
  return { ok: true as const, value: n };
};
const r = result(2);
console.log(r.ok ? r.value + 1 : r.value.length);
const s = result(-1);
console.log(s.ok ? s.value + 1 : s.value.length);
function mixed(n: number) {
  if (n === 0) return { value: 1 };
  return { value: "one" };
}
console.log(mixed(0).value, mixed(1).value);
