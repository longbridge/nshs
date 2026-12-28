// Properties of JSX.Element and function types read by name.
declare namespace JSX {
  type Element =
    | string
    | number
    | boolean
    | null
    | undefined
    | Node
    | (() => Element)
    | Element[];
}
class Node {
  constructor(public id: number) {}
}
interface Props {
  header?: JSX.Element;
  children?: JSX.Element;
  draw?: (ctx: number, more?: string) => void;
  onLayout?: (e: { w: number }) => void;
  title: string;
}
function show(e: JSX.Element): string {
  if (e === null || e === undefined || typeof e === "boolean") return "-";
  if (typeof e === "function") return "f:" + show(e());
  if (Array.isArray(e)) return "[" + e.map(show).join() + "]";
  if (e instanceof Node) return "#" + e.id;
  return String(e);
}
function page(p: Props) {
  p.draw?.(1);
  p.onLayout?.({ w: 3 });
  return p.title + show(p.header) + show(p.children);
}
const base: any = {
  title: "t",
  header: new Node(4),
  draw: (c: number) => console.log("draw", c),
  onLayout: (e: any) => console.log("layout", e.w),
};
base.children = [1, "x", null].map((v) => v);
console.log(page(base));
const merged: any = {};
Object.defineProperty(merged, "header", {
  get() {
    return () => "H";
  },
  enumerable: true,
});
merged.title = "m";
merged.children = () => [new Node(1), "s"].length;
console.log(page(merged));
const src = { title: "z", header: "h", extra: 1 };
console.log(page(src), page({ ...src, children: [1, 2] }));
function rd(p: { header?: JSX.Element }) {
  return show(p.header);
}
console.log(rd(base), rd(merged), rd({}), rd(src));
class S {
  header = new Node(9);
  draw(n: number) {
    console.log("S.draw", n);
  }
  title = "s";
}
console.log(page(new S()));
const el: JSX.Element = merged.header;
console.log(typeof el);
const x: any = base;
const hd = (x as Props).header;
console.log(show(hd), typeof (x as Props).draw);
export {};
