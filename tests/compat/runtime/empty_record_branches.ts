// `{}` beside a record in a conditional.
type Raw = Record<string, unknown>;
const r: Raw = JSON.parse('{"a":1,"b":2}');
const n: Record<string, number> = { a: 1 };
const a = r ? r : {};
console.log(Object.keys(a));
console.log(Object.keys(r ? r : {}), Object.values(n ? n : {}), Object.entries(n ?? {}));
console.log(Object.entries(r || {}).length, Object.entries(r ?? {}).length);
function k(c: boolean) { return Object.entries(c ? r : {}).map(([k, v]) => k + v).join() }
console.log(k(true), k(false));
