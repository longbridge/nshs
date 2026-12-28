const k = "z" + 1; const r: Record<string, number> = { a: 1, get [k]() { return 3; } }; console.log(r[k]);
const q: Record<string, number> = { get x() { return 3; } };
export {}