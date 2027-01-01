// A union one of whose members has nothing (`undefined` or `null`) in a
// property: the property read from objects that were parsed or written here,
// and what a test of it says of the object.
type Worn = { slot: string; label: string; unread: number };
type None = { slot?: undefined };
type Why = { slot: null; why: string };

function ask<T>(s: string): T {
  return (JSON.parse(s) as { ok?: T }).ok as T;
}
const some = ask<Worn | None>('{"ok":{"slot":"Ring 2","label":"Ring","unread":3}}');
const none = ask<Worn | None>('{"ok":{}}');
console.log(some.slot, none.slot);

const written: Worn = { slot: "here", label: "Here", unread: 1 };
const all: (Worn | None)[] = [some, none, written, {}];
const swapped: (None | Worn)[] = all;
console.log(all.map((x) => x.slot), swapped.map((x) => x.slot));

const strict = (x: Worn | None) => (x.slot === undefined ? -1 : x.unread);
const turned = (x: Worn | None) => (undefined !== x.slot ? x.unread : -1);
const loose = (x: Worn | None) => (x.slot == null ? -1 : x.unread);
const truthy = (x: Worn | None) => (x.slot ? x.unread : -1);
const type = (x: Worn | None) => (typeof x.slot === "string" ? x.unread : -1);
const typeNone = (x: Worn | None) => (typeof x.slot === "undefined" ? -1 : x.unread);
function early(x: Worn | None): string {
  if (x.slot === undefined) return "none";
  return x.label + x.slot.length;
}
for (const f of [strict, turned, loose, truthy, type, typeNone, early]) {
  console.log(all.map((x) => f(x)).join());
}

const why = (x: Worn | Why) => (x.slot === null ? x.why : x.label);
console.log(why(written), why({ slot: null, why: "lost" }), why(JSON.parse('{"slot":null,"why":"far"}')));

// A falsy string is not nothing.
const empty: Worn = { slot: "", label: "Empty", unread: 7 };
console.log(strict(empty), truthy(empty), early(empty));

// Results, told apart by `error`.
type Result<T> = { value: T; error?: undefined } | { value?: undefined; error: string };
function show(r: Result<number>): string {
  if (r.error !== undefined) return "failed: " + r.error;
  return "got " + r.value.toFixed(1);
}
console.log(show({ value: 2 }), show({ error: "no" }), show(JSON.parse('{"value":4}')), show(JSON.parse('{"error":"x"}')));

// Values of several types, one of them literal.
type Mixed = { k: true; a: number } | { k: "x"; b: string } | { k?: undefined; c: boolean };
function mixed(m: Mixed): string {
  if (!m.k) return "c" + m.c;
  if (m.k === "x") return "b" + m.b;
  return "a" + m.a;
}
console.log(mixed({ k: true, a: 1 }), mixed({ k: "x", b: "two" }), mixed({ c: false }));

// An optional property that may also be there.
type Maybe = { tag?: string; n: number } | { tag?: undefined; m: number };
function maybe(x: Maybe): string {
  return x.tag ? x.tag.toUpperCase() + x.n : "none";
}
console.log(maybe({ tag: "t", n: 1 }), maybe({ n: 2 }), maybe({ m: 3 }));
