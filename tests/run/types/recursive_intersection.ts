type Block = { type: "para"; content: Inline[] } | ({ type: "codeBlock" } & Code);
type Inline = { type: "text"; text: string } | ({ type: "custom" } & Custom);
interface Code { code: string; content?: Inline[] }
interface Custom { name: string; children?: Block[] }
interface Ev { code: Code }
interface Props { onAction?: (e: Ev) => void; blocks?: Block[] }
function show(p: Props) { console.log(JSON.stringify(p.blocks)); }
show({ blocks: [{ type: "codeBlock", code: "c" }] });
show({ blocks: [{ type: "codeBlock", code: "c", content: [{ type: "custom", name: "x", children: [{ type: "para", content: [] }] }] }] });
