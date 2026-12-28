// Elements, properties and deleting through any: arrays and objects are
// written as the values they are.
const o: any = { a: 1, b: 2, c: "x" };
delete o.a;
delete o["b"];
console.log(
  o,
  "a" in o,
  o.hasOwnProperty("c"),
  o.hasOwnProperty("a"),
  Object.prototype.hasOwnProperty.call(o, "c"),
);
const xs: any = [1, 2, 3];
xs[0] = 10;
xs[3] = 4;
console.log(xs, xs.length);
const k = "dyn";
o[k] = 5;
o.q = ["r"];
o["w" + 1] = { z: 1 };
console.log(o, o.dyn, o.w1.z);
o.dyn += 2;
o.dyn++;
o.q[0] = "s";
console.log(o.dyn, o.q);
const nums: any = [1, 2];
nums.push(3);
nums.push(4);
console.log(nums, nums.length, nums.pop(), nums.shift(), nums);
const typed: number[] = [1, 2];
const ta: any = typed;
ta.push(3);
console.log(typed.length, typed);
ta.reverse();
ta.splice(0, 1);
ta.unshift(7);
ta.sort();
console.log(typed);
ta[0] = 42;
console.log(typed[0]);
ta.length = 1;
console.log(typed);
{
  const a: any = [1, 2];
  const k: any = 1;
  const s: any = "héy";
  console.log(a[5], a[k], a["1"], a[-1], a[0.5], s[0], s[1], s[9], s["length"], s["2"]);
  const o: any = { 1: "one", x: 2 };
  console.log(o[1], o["1"], o[2]);
  const ts: any = [1, 2] as number[];
  console.log(ts[7], ts[1]);
  class P {
    v = 1;
  }
  const p: any = new P();
  console.log(p[0], p["v"]);
  const d: any = {} as Record<string, number>;
  d[3] = 4;
  console.log(d[3], d);
  o[2] = "two";
  o[k] = "uno";
  console.log(o, Object.keys(o));
  a["0"] = 26;
  a.length = 3;
  a[a.length - 1] = 99;
  console.log(a);
}
