interface J { type: string; attrs?: Record<string, unknown>; content?: J[]; text?: string }
const j: J = { type: "doc", content: [{ type: "d", attrs: { open: true } }, { type: "e" }] };
const doc = j as { content: { attrs?: { open?: boolean } }[] };
console.log(doc.content[0].attrs?.open, doc.content[1].attrs?.open);
const r: Record<string, unknown> = { a: 1, b: "x", c: { d: [1] } };
const t = r as { a: number; b?: string; z?: number; c: { d: number[] } };
console.log(t.a + 1, t.b, t.z, t.c.d.length);
t.a = 5; console.log(r.a, r === (t as unknown));
const u = r as { b: number };
try { console.log(u.b); } catch (e) { console.log(e.name); }
