// Older settings need not have every property of the current type.
interface Settings {
  size: number;
  lang: string;
}
const defaults: Settings = { size: 1, lang: "en" };
const kept = JSON.parse('{"size":2}') as Settings;
console.log("lang" in kept);
console.log(JSON.stringify({ ...defaults, ...kept }));

function read<T>(s: string, fallback: T): T {
  return { ...fallback, ...(JSON.parse(s) as T) };
}
console.log(JSON.stringify(read('{"size":3}', defaults)));
console.log(JSON.stringify(read('{"theme":"dim","size":0}', defaults)));

// A missing number keeps the earlier value. An own undefined replaces it.
interface Video { width: number; duration: number }
const info: Video = { width: 320, duration: 45 };
const file = JSON.parse('{"width":640}') as Video;
console.log(JSON.stringify({ ...info, ...file }));
const explicit = { duration: undefined };
console.log(JSON.stringify({ ...info, ...explicit }));
const prior = { ...info, ...explicit, ...file };
console.log("duration" in prior, prior.duration, JSON.stringify(prior));
function inherit(a: { x?: Settings }, b: { x: Settings }) {
  return { ...a, ...b };
}
console.log(JSON.stringify(inherit({ x: defaults }, JSON.parse("{}") as { x: Settings })));
const cleared: Video = { width: 640, duration: file.duration };
const merged = { ...info, ...cleared, ...file };
console.log("duration" in merged, merged.duration);

// Capture earlier values before evaluating the next source, and read each getter once.
let log = "";
const base = { get volume() { log += "a"; return 5; }, get title() { log += "b"; return "clip"; } };
function next() {
  log += "n";
  return { get volume() { log += "c"; return 6; } };
}
const missing = JSON.parse("{}") as { volume: number; title: string };
console.log(JSON.stringify({ ...base, ...next(), ...missing }), log);
const reset = { get volume(): number | undefined { log += "d"; return undefined; } };
console.log(JSON.stringify({ ...base, ...reset }), log);
const title = { title: "old" };
console.log(JSON.stringify({ ...title, ...base, ...missing }), log);

// A present override determines the result type even if the earlier field differs.
const other = { size: "large" };
console.log({ ...defaults, ...other }.size.toUpperCase());

// An inherited getter is not an own field and must not run during spread.
class Track {
  get duration(): number { log += "prototype"; return 9; }
}
const track: { duration: number } = new Track();
console.log(JSON.stringify({ ...info, ...track }), log);

// A shape match alone cannot skip observable reads of earlier sources.
let reads = 0;
const first: Video = { width: 1, get duration() { reads++; return 2; } };
console.log(JSON.stringify({ ...first, ...info }), reads);
const empty = JSON.parse("{}") as Video;
console.log(JSON.stringify({ ...empty, ...empty }));
console.log(JSON.stringify({ ...info, ...file, ...empty }));
console.log(JSON.stringify({ ...info, ...cleared }));

// Overwrites can arrive in a different order without moving earlier keys.
const rotated = JSON.parse('{"duration":0,"width":1}') as Video;
const named = { name: "next", duration: 8, enabled: false, width: 4 };
console.log(JSON.stringify({ ...info, ...rotated }));
console.log(JSON.stringify({ ...info, ...named }));
const subset: { width: number } = { ...info, ...rotated };
console.log(subset.width);
