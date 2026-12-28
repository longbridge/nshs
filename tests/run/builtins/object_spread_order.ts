// The order of the properties of an object literal with spreads.
const p = { a: 1, b: 2, c: 3 };
console.log({ ...p, a: 5 }, { ...{ c: 9 }, ...p }, { d: 0, ...p, a: 7, d2: 1 });
const m: Record<string, number> = { z: 1, "2": 2 };
m["1"] = 3;
m["10"] = 4;
m["9"] = 5;
m.a = 6;
console.log(
  JSON.stringify(m),
  Object.keys(m),
  Object.entries(m).join(),
  Object.values(m),
  m,
);

const c = { ...m, "0": 9 };
console.log(c);
export {};
const q: { a?: number; b?: number } = { b: 1 };
console.log(
  { ...q, a: 3 },
  { x: 1, ...q, b: 4, ...(q.a ? { a: 1 } : {}) },
  {
    get g() {
      return 1;
    },
    ...p,
    b: () => 1,
  },
);
