// The rows of an `as const` table with lists of different lengths.
const cases = [["none", []], ["one", ["a"]], ["two", ["a", "b"]], ["n", [1, 2, 3]]] as const;
for (const [name, keys] of cases) { console.log(name, keys.length, [...keys], keys.join("-"), keys.map((k) => k + "!").length, keys.length > 0 ? keys[0] : "-"); for (const k of keys) console.log(k); }
const ks = cases.map((c) => c[1]); console.log(ks[1].length, ks.map((k) => k.length));
const rows = [["a", ["x"]], ["b", []]] as const; for (const [n, r] of rows) { console.log(n, r.length, r.includes("x" as never)); for (const x of r) console.log(x); }
function total(xs: readonly (readonly string[])[]) { let n = 0; for (const x of xs) n += x.length; return n; } console.log(total([cases[0][1], cases[2][1]]));
