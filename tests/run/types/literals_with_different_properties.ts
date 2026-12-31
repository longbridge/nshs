// Object literals of one array with different properties: functions, objects
// and spread ones too.
const os = [{ a: 1 }, { a: 2, f: () => 3, o: { x: 1 } }];
for (const x of os) {
  console.log(x.f?.(), x.o?.x);
  if (x.f) console.log(x.f());
}
console.log(os, Object.keys(os[0]));
os[0].f = () => 4;
console.log(os.map((x) => x.f?.()));
const base = { a: 1 };
const spread = [{ ...base }, { ...base, b: "q" }, { ...base, b: "r", c: [1] }];
console.log(spread, spread[0].b, spread[1].b?.length, spread[2].c?.[0]);
spread[0].b = "z";
console.log(spread[0]);
