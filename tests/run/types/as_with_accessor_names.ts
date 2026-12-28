// `as` to a type with narrower properties, one of whose names is an accessor
// of a class somewhere in the program.
interface Node {
  type: string;
  attrs?: Record<string, unknown>;
  content?: Node[];
}
class Panel {
  constructor(private readonly text: string) {}
  get content(): string {
    return this.text;
  }
}
const doc = (): Node => ({ type: "doc", content: [{ type: "p", attrs: { open: true }, content: [{ type: "q" }] }] });
const a = doc() as { content: { attrs?: { open?: boolean } }[] };
const b = doc() as { content: { type: string; content: { type: string }[] }[] };
const show = (x: { content: string }): string => x.content;
console.log(a.content[0].attrs?.open, b.content[0].content[0].type, show(new Panel("text")));
