// Each name taken from an array literal has the type of its own element.
export {};
interface P { name: string }
const p = (): P => ({ name: "a" });
const n = (): number => 1;
const [who, count] = [p(), n()];
console.log(who.name + String(count + 1));
function h() { const [a, b = 3, ...r] = [p(), n(), "s", true]; console.log(a.name, b + 1, r); let [x, y] = ["s", 1]; x += "t"; y++; console.log(x, y); }
h();
const [q, [r]] = [1, ["s"]]; console.log(q + 1, r.length);
