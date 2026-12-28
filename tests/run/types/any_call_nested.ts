// Objects (`JSON.parse`) passed to functions reached through `any`: in the
// properties of a value that became `any`.
type Reason = "a" | "b";
function make(f: any): any { return f; }
const h: any = make((details: { open: boolean; reason: Reason }) => console.log(details.open, details.reason));
const data: any = JSON.parse('{"open":true,"reason":"a"}');
h(data);
interface P { onCheckedChange?: (details: { checked: boolean }) => void }
const p: P = { onCheckedChange: (d) => console.log(d.checked) };
const q: any = p;
const g: any = q["onCheckedChange"];
const cd: any = JSON.parse('{"checked":true}');
if (typeof g === "function") g(cd);
const r: any = {};
r["checked"] = false;
if (typeof g === "function") g(r);
// A function taking `any` used as one taking an object type.
{
  type Props = { onChange?: (d: { n: number }) => void };
  const C: (props: Props) => void = (props: any): void => {
    const f: any = props.onChange;
    const data: any = JSON.parse('{"n":7}');
    if (typeof f === "function") f(data);
  };
  C({ onChange: (d) => console.log("n", d.n) });
}
