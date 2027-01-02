// An absent object short-circuits to undefined, even if its type makes
// the result of && a boolean or number rather than a union.
export {};
interface Area { act: number }
const areas: Record<string, Area> = { on: { act: 1 }, off: { act: 0 } };
const found = ["on", "gone", "off"].map(id => areas[id]);
console.log(found.filter(a => a && a.act === 1).length);

const list: Area[] = [];
const submit = (): boolean => list[0] && list[0].act === 1;
console.log(submit() ? "yes" : "no", submit() === undefined, submit() ?? true);
list.push(areas.off);
console.log(submit(), submit() === undefined, submit() ?? true);

let reads = 0, calls = 0;
function read(id: string): Area { reads++; return areas[id]; }
function enabled(id: string): boolean {
  return read(id) && (++calls, areas[id].act === 1);
}
function count(id: string): number { return areas[id] && areas[id].act; }
for (const id of ["on", "gone", "off"]) {
  const value = enabled(id);
  console.log(id, typeof value, value, count(id) ?? 42);
}
console.log(reads, calls);
const notify: () => void = () => list[1] && enabled("on");
notify();
console.log(reads, calls);

// Only the tested reference is known to be present, and only on one edge.
function guarded(key: string, next: string) {
  let a = areas[key];
  if (!a) return "missing";
  const first = a.act;
  a = areas[next];
  try {
    return first + ":" + a.act;
  } catch (e) {
    return e instanceof TypeError ? "changed" : "unexpected";
  }
}
console.log(guarded("gone", "off"), guarded("on", "off"), guarded("on", "gone"));
