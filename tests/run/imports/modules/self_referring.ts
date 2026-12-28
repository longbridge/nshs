export interface Tree { text?: string; children?: Tree[] }
export default function shown(t: Tree) {
  return `<${textOf(t)}>`;
}
const textOf = (t: Tree): string => (t.text ?? "") + (t.children ?? []).map(textOf).join("");
