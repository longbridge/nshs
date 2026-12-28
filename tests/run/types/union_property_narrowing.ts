// A property of a value of a union of object types is narrowed by tests and
// by writes, in functions and at module level.
type Q = { nam?: string; k: number };
class P {
  nam?: string = "p";
  n = 1;
}
const u: P | Q = Math.random() < 2 ? { nam: "q", k: 1 } : new P();
function f(u: P | Q) {
  if (u.nam) console.log(u.nam.length);
  u.nam = "a";
  return u.nam.length;
}
console.log(f(u));
export {};
class K {
  nam?: string;
  k = 1;
}
const v2 = new K();
v2.nam = "again";
v2.nam.length;
interface R {
  nam?: string;
  k: number;
}
const w: R = v2;
w.nam = "again";
w.nam.length;
let w2: R = v2;
w2.nam = "again";
w2.nam.length;
export {};
