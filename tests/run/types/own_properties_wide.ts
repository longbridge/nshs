// The own properties of objects of a type with many optional ones, most of
// them left out.
interface Style {
  a0?: number; a1?: string; a2?: boolean; a3?: boolean; a4?: number | string; a5?: { x: number };
  a6?: number; a7?: number; a8?: string; a9?: () => number; b0?: number; b1?: number; b2?: string;
  b3?: boolean; b4?: number; b5?: number; b6?: string | null; b7?: number; b8?: boolean; b9?: string;
}
const show = (s: Style): void => {
  console.log(JSON.stringify(s), Object.keys(s).join(), s);
};

show({});
show({ b9: "last", a0: 0 });
show({ b3: false, a2: true, b7: NaN, a4: "x", b6: null });
show({ a5: { x: 1 }, a1: undefined, b0: undefined });

// Given later, one at a time.
const s: Style = { b4: 1, a1: "one" };
s.a3 = false;
show(s);
s.a6 = 6;
show(s);
s.b8 = true;
show(s);
delete s.b4;
show(s);
console.log("b8" in s, "b4" in s, "a0" in s, Object.hasOwn(s, "a3"));

for (const k in s) console.log(k);

// Spread.
const base: Style = { a7: 7, b2: "base" };
show({ ...base, a0: 1 });
