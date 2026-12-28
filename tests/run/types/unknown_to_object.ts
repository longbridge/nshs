// A JSON object in an `unknown`, cast to an object type or a union of them,
// reads by name.
type Resolved = { depth: number; parent: string };
type Bot = { kind: "bot"; id: string };
type Cat = { kind: "cat"; id: string; n: number };
const r: any = JSON.parse('{"a":{"depth":1,"parent":"x"},"b":{"kind":"cat","id":"i","n":3}}');
const u: unknown = r.a;
const x = u as Resolved;
console.log(x.depth, x.parent);
const u2: unknown = r.b;
const y = u2 as Bot | Cat;
console.log(y.kind, y.kind === "cat" ? y.n : -1);
