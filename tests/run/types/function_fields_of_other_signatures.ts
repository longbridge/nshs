// Function properties of fewer parameters, narrower results or wider
// parameters than required.
const direct: { g: (x: number) => boolean } = { g: () => true };
console.log(direct.g(1));
const fewer = { g: () => true };
const more: { g: (x: number) => boolean } = fewer;
console.log(more.g(1));
const narrow = { g: (x: number) => x };
const wide: { g: (x: number) => number | void } = narrow;
console.log(wide.g(4));
interface Handler {
  on: (x: number, y: string) => number | string;
  n: number;
  m(k: string): string;
}
class Impl {
  on = (x: number) => x * 2;
  n = 3;
  m() {
    return "m" + this.n;
  }
}
class Impl2 extends Impl {
  on = () => 7;
}
const hs: Handler[] = [
  new Impl(),
  new Impl2(),
  { on: (x, y) => x + y, n: 1, m: (k) => k },
];
for (const h of hs) console.log(h.on(1, "a"), h.n, h.m("z"));
function run(h: Handler) {
  h.n++;
  return h.on(h.n, "!");
}
console.log(hs.map(run).join(), run(new Impl()));
class Base {
  cb: (e: { id: number }) => void = (e) => console.log("base", e.id);
}
interface Src {
  cb: (e: { id: number; more: string }) => void;
}
const src: Src = new Base();
src.cb({ id: 5, more: "x" });
