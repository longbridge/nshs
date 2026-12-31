// Type arguments and element types found from the type expected.
const a: ReadonlySet<number> = new Set();
function box<T>(v: T): T { return v; }
const b = box<ReadonlySet<number>>(new Set());
const c = box<Set<number>>(new Set());
const d: ReadonlyMap<string, number> = new Map();
console.log(a.size, b.size, c.size, d.size);
{
type Keyframe = { value: number | string; offset?: number; easing?: string };
function play(frames: (number | string | Keyframe)[]) { for (const f of frames) console.log(typeof f === "object" ? `${f.offset}:${f.value}:${f.easing}` : f); }
const frames = [0, { offset: 0.4, value: 1 }, { offset: 0.52, value: 1 }, 0];
play(frames);
}
