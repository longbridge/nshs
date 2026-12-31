// What is written to a tuple through a wider type is checked against the type
// of its element there, also numbers and booleans (stored boxed).
const p: [string, number] = ["a", 1];
const w: [string, unknown] = p;
console.log(w.length, p[1] + 1);
try { w[1] = "bad"; console.log("written", w[1]); } catch (e) { console.log((e as Error).name, (e as Error).message); }
w[1] = 5;
console.log(p, p[1] + 1);
const q: [number, boolean] = [1, true];
const arr: (number | boolean)[] = q;
try { arr[0] = false; console.log("written", arr[0]); } catch (e) { console.log((e as Error).name, (e as Error).message); }
arr[0] = 7; arr[1] = false;
console.log(q, q[0] + 1, !q[1]);
const wrong: any = [["x"], "a"];
try {
  const pair = wrong as [string, string[]];
  console.log(pair[0].toUpperCase());
} catch (e) {
  console.log((e as Error).message);
}
try {
  const parsed: [string, number] = JSON.parse("[1, 2]");
  console.log(parsed);
} catch (e) {
  console.log((e as Error).message);
}
