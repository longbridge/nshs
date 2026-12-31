const u: any = new Uint8Array([3, 4]);
console.log(u[0], u["1"], u[2], Object.keys(u), "0" in u, "2" in u, Object.hasOwn(u, "1"), u.length);
u[1] = 300;
u["0"] = -1;
u[9] = 1;
const key: any = "1";
console.log(u[key], u[key], u, Object.entries(u), Object.keys(u.buffer));
const f: any = new Float32Array([0.5, 1.5]).subarray(1);
f[0] = 2.25;
console.log(f[0], f["0"], f[1]);
const b: any = new BigInt64Array([5n]);
const zero: any = "0";
console.log(b[zero]);
const c: any = new Uint8ClampedArray(2);
c[0] = 300;
c[1] = 2.5;
console.log(c);
const t: any = ["a", 1] as [string, number];
console.log(t[0], t["1"], Object.keys(t), t.length);
const ks: string[] = [];
for (const k in u) ks.push(k);
console.log(ks, { ...u });

interface L { x: number; y: number; w: number; }
function lay(i: number): L | null { return i > 0 ? { x: 1, y: 2, w: 3 } : null; }
const rows = () => [0, 1].map((i) => {
  const row = lay(i);
  return row && { y: row.y, w: row.w };
});
console.log(rows());
