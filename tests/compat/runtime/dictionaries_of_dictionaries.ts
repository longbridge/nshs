// Dictionaries read out of a dictionary, their values objects or nothing.
type Answer = {} | null | ((...args: any[]) => unknown);
const all: Record<string, Record<string, Answer>> = { a: { x: 1, y: null, z: () => 5 } };
const one = all["a"];
console.log(Object.keys(one).join(), one.x, one.y, typeof one.z);
console.log(Object.keys({ ...all["a"], w: "w" }).join(), all["b"] === undefined);

type Place = { at: number };
const places: Record<string, Record<string, Place | null>> = { p: { here: { at: 1 }, there: null } };
console.log(places["p"]["here"]?.at, places.p.there?.at);
for (const [name, of] of Object.entries(places)) {
  for (const k in of) console.log(name, k, of[k]?.at);
}

const parsed: unknown = JSON.parse('{"q":{"r":{"at":2},"s":null}}');
const typed = parsed as Record<string, Record<string, Place | null>>;
console.log(typed.q.r?.at, typed.q.s);

const deep: Record<string, Record<string, Record<string, Place | undefined>>> = { a: { b: { c: { at: 3 } } } };
console.log(deep.a.b.c?.at, deep["a"]["b"]["d"]);
