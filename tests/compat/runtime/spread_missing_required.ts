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

// Earlier value of another type must not throw when a later spread lacks the key.
const conf = { port: 80, host: "h" };
const load = (): { port: string; host: string } => JSON.parse('{"host":"z"}');
const mergedConf = { ...conf, ...load() };
console.log(mergedConf.host);
const dynConf: { port: any; host: string } = { port: 80, host: "h" };
const mergedDyn = { ...dynConf, ...load() };
console.log(mergedDyn.host);

// Record merge with named properties, arrays/objects, class instances, JSON.parse, and optionals.
const withNamed = { ...info, ...rotated, duration: 99 };
const withNamedMiss = { ...info, ...file, duration: 99 };
const withNamedType = { ...info, ...rotated, duration: "long" };
console.log(JSON.stringify(withNamed), JSON.stringify(withNamedMiss), JSON.stringify(withNamedType));

interface Complex { items: number[]; meta: { tag: string }; }
const c1: Complex = { items: [1, 2], meta: { tag: "a" } };
const c2: Complex = { items: [3], meta: { tag: "b" } };
const cMiss = JSON.parse('{"items":[4]}') as Complex;
console.log(JSON.stringify({ ...c1, ...c2 }), JSON.stringify({ ...c1, ...cMiss }));

class Point {
  x: number;
  y: number;
  constructor(x: number, y: number) { this.x = x; this.y = y; }
  get sum(): number { return this.x + this.y; }
}
class Point3 extends Point {
  z: number;
  constructor(x: number, y: number, z: number) { super(x, y); this.z = z; }
}
const p1 = new Point(1, 2);
const p2 = new Point(3, 4);
const p3: Point = new Point3(5, 6, 7);
console.log(JSON.stringify({ ...p1, ...p2 }), JSON.stringify({ ...p1, ...p3 }));

const jsonComplete = '{"width":800,"duration":12}';
const jsonPartial = '{"width":900}';
console.log(
  JSON.stringify({ ...info, ...(JSON.parse(jsonComplete) as Video) }),
  JSON.stringify({ ...info, ...(JSON.parse(jsonPartial) as Video) }),
);

interface OptVideo { width?: number; duration?: number; }
const optFull: OptVideo = { width: 10, duration: 20 };
const optPart: OptVideo = { width: 10 };
const optUndef: OptVideo = { width: 10, duration: undefined };
console.log(
  JSON.stringify({ ...info, ...optFull }),
  JSON.stringify({ ...info, ...optPart }),
  JSON.stringify({ ...info, ...optUndef }),
  "duration" in { ...info, ...optUndef },
);

// A call can change an earlier source before returning an incomplete record.
const snapshot: Video = { width: 100, duration: 15 };
function revise(): Video {
  snapshot.duration = 30;
  return file;
}
console.log(JSON.stringify({ id: "v", ...snapshot, ...revise() }), snapshot.duration);

// A prototype getter must not turn an omitted option into an override.
const inherited: OptVideo = new Track();
console.log(JSON.stringify({ ...info, ...inherited }), log);

// An extra key changes the shape, but not how declared fields are copied.
interface Row { value: number | string; label: string | null; apply: (x: number) => number }
const row: Row = { value: 3, label: "old", apply: (x: number) => x };
const extended = { label: null, extra: true, value: "new", apply: (x: number) => x + 1 };
const update: Row = extended;
const changed = { ...row, ...update };
console.log(changed.apply(2), JSON.stringify(changed), Object.keys(changed).join());

// A narrower optional value still fits the later field's union.
const optional: { value?: number } = { value: 42 };
const wider: { value: number | string } = JSON.parse("{}");
console.log(({ ...optional, ...wider }).value);

// Read the getter even when another writer supplies the final value.
let count = 0;
const replaced = { ...row, ...{ get value() { count++; return 1; } }, value: 2 };
console.log(replaced.value, count);

// A named getter read precedes the spread, including on a shape miss.
const source: { a: number } = JSON.parse('{"a":2,"extra":3}');
const trigger = { get first() { source.a = 99; return 0; } };
console.log(({ first: trigger.first, ...{ a: 1 }, ...source }).a);

// The declared order is not necessarily the order in which getters run.
interface Pair { a: number; b: number }
let visits = 0;
const reverse: Pair = { get b() { visits++; return 6; }, get a() { return visits; } };
const ordered = { ...reverse, b: 8 };
console.log(ordered.a, ordered.b, visits);

interface WithMethod { a: number; m(): number }
const withMethod: WithMethod = { get a() { return 1; }, m() { return 2; } };
const copied = { ...withMethod };
console.log(copied.m(), copied.a);
