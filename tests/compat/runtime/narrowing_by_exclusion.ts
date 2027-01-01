// What is left when a chain of comparisons fails: each of them may have.
export {};
type Step = { kind: "start" } | { kind: "move"; id: string } | { kind: "stop"; id: string };
const id = (s: Step): string => {
  if (s.kind !== "move" && s.kind !== "stop") return "";
  return s.id;
};
const language = (code: string): "en" | "zh" | null => {
  if (code !== "en" && code !== "zh") return null;
  return code;
};
console.log(id({ kind: "move", id: "x" }), id({ kind: "start" }), language("en"), language("fr"));

// The length of a tuple tells which one it is.
type Entry = [string, number] | [boolean, number, string];
function text(e: Entry): number {
  return e.length === 3 ? e[2].length : e[0].length;
}
console.log(text(["qq", 2]), text([true, 3, "zzz"]));
