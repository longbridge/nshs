// A function called as one without a result: native code calls it through
// its trampoline. What the caller holds then stays alive.
type Listener = (v: number[]) => void;

class Counts {
  total = 0;
  readonly add = (v: number[]) => (this.total += v.length);
}

function each(lists: number[][], listener: Listener): string {
  // (Nothing but this frame has these.)
  const seen = lists.map((l) => l.concat(l));
  for (const list of seen) listener(list);
  return seen.map((l) => l.join("")).join(" ");
}

const counts = new Counts();
const texts: string[] = [];
const say = (v: number[]) => texts.push(v.map((x) => `<${x}>`).join(""));
for (let i = 0; i < 3; i++) {
  const lists = [[i], [i, i + 1], [i, i + 1, i + 2]];
  console.log(each(lists, counts.add), each(lists, say));
}
console.log(counts.total, texts.length, texts[2]);

// The frames of an error thrown there are all known.
const fail = (v: number[]) => {
  if (v.length > 2) throw new Error("too long");
  return v.length;
};
try {
  each([[1], [1, 2]], fail);
} catch (e) {
  const stack = (e as Error).stack ?? "";
  console.log((e as Error).message, stack.includes("each"));
}
