// nsh-core/nshs#68
function pick<T extends string>(p: { items: { value: T }[]; onPick: (v: T) => void }): void {
  p.onPick(p.items[1].value);
}
let picked: "a" | "b" = "a";
pick({ items: [{ value: "a" }, { value: "b" }], onPick: (v) => { picked = v; } });
console.log(picked);
export {};

interface Option<T> {
  value: T;
  label?: string;
}
interface Props<T extends string> {
  options: Option<T>[];
  change: (v: T) => void;
}
function choose<T extends string>(p: Props<T>): void {
  p.change(p.options[0].value);
}
let chosen: "x" | "y" | "z" = "z";
choose({ options: [{ value: "x", label: "X" }, { value: "y" }], change: (v) => { chosen = v; } });
console.log(chosen);

function free<T>(p: { items: { value: T }[]; onPick: (v: T) => void }): void {
  p.onPick(p.items[0].value);
}
let last: string = "";
free({ items: [{ value: "a" }, { value: "b" }], onPick: (v) => { last = v; } });
console.log(last);
