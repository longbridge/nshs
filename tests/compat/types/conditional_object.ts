// nsh-core/nshs#65
interface Full {
  nodes: number[];
  note?: string;
}
const full = (t: number[] | Full) => (Array.isArray(t) ? { nodes: t } : t);
console.log(full({ nodes: [], note: "n" }).note, full([1]).note);
export {};

const swapped = (t: number[] | Full) => (!Array.isArray(t) ? t : { nodes: t });
console.log(swapped({ nodes: [], note: "m" }).note, swapped([1]).nodes.length);
