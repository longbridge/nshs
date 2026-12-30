// Properties read by names made at run time, again and again.
class Point {
  x: number;
  y = 2;
  label: string | undefined = undefined;
  constructor(x: number) {
    this.x = x;
  }
  get sum(): number {
    return this.x + this.y;
  }
  get nothing(): undefined {
    return undefined;
  }
  size(): number {
    return 2;
  }
}
const literal = { a: 1, b: "two", c: undefined, get d(): number { return this.a + 1; }, name: "me" };
const added: any = new Point(5);
added.extra = "extra";
const values: any[] = [new Point(1), literal, added, { z: 1 }, [1, 2, 3], "text", (a: number) => a, null];
const keys = ["x", "y", "label", "sum", "nothing", "a", "b", "c", "d", "name", "length", "extra", "none", "z", "1"];

function read(round: number): string {
  let out = "";
  for (const v of values) {
    if (v === null) continue;
    for (const k of keys) {
      // (Another string with the same text each time.)
      const key = round % 2 === 0 ? k : (k + "!").slice(0, -1);
      if (typeof v === "function" && k === "name") continue;
      const got: any = v[key];
      if (got !== undefined) out += `${k}=${typeof got === "function" ? "f" : String(got)} `;
    }
    out += "| ";
  }
  return out;
}
const first = read(0);
console.log(first);
let same = 0;
for (let i = 1; i < 200; i++) if (read(i) === first) same++;
console.log(same);
// What is added, taken away or changed later is seen.
const late: any = new Point(9);
const key = "late" + String(late.x);
console.log(late[key], late["x"]);
late[key] = 1;
late["x"] = 10;
console.log(late[key], late["x"]);
delete late[key];
console.log(late[key], typeof late["size"]);
// Remainders and fixed decimals.
console.log(7 % 3, -7 % 3, 7.5 % 2, 5 % 0, 2 ** 60 % 7, 1 / (-4 % 2));
console.log((1.005).toFixed(2), (-0.001).toFixed(2), (2.5).toFixed(0), (1e20).toFixed(3), (123.456).toFixed(1), (1e-7).toFixed(10));
