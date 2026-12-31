// Tuples of a string and a number, used as arrays through `any` and `unknown`.
export {};
function pair(): [string, number] { return ["x", 1]; }
const x: any = pair();
const y = x as any[];
console.log(y.length, y[0], Array.isArray(x));
const holder: any = { p: pair() };
const list: unknown[] = holder.p;
console.log(list.length, list.map((v) => typeof v).join());
console.log(new Map(holder.q ?? [holder.p]).get("x"));
const wide: any[] = [pair(), [true, "y"] as [boolean, string]];
for (const [a, b] of wide) console.log(a, b);
const t = pair(); t[1] += 2; t[0] = t[0] + t[1];
console.log(t, JSON.stringify(t), t.length, [...t].reverse());
