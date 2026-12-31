// Functions in arrays made through `any`, called in another way than those
// of the array's type are.
type F = (v: number) => void;
const said: string[] = [];
const say = (...a: unknown[]) => said.push(a.join(" "));
const any1: any = (v: any) => say("any", v);
const rest: any = (...a: any[]) => say("rest", a.length, a[0]);
const none: any = () => say("none");
const num = (v: number) => {
  say("num", v);
};

// An array used as one of functions.
const xs: any[] = [any1, rest, none, num];
const fs = xs as F[];
for (const f of fs) f(1);
fs.forEach((f, i) => f(i));
console.log(fs === (xs as unknown), xs[0] === any1, fs[0] === any1, xs.indexOf(rest), fs.includes(num));
xs[1](1, 2, 3);
console.log(xs[2].length, xs[0].name, said.splice(0));

// Added later, through what still has it as `any`.
class Bus {
  handlers: F[] = [];
  named: Record<string, F[]> = {};
  maybe?: F[];
  emit(v: number) {
    for (const h of this.handlers) h(v);
    for (const h of this.maybe ?? []) h(v);
    for (const k of Object.keys(this.named)) for (const h of this.named[k]) h(v);
  }
}
const bus = new Bus();
const dyn: any = bus;
dyn.handlers.push(any1, num);
dyn.handlers[2] = rest;
(bus.handlers as any[]).push(none);
(bus.handlers as unknown[]).unshift(any1);
dyn.maybe = [any1];
dyn.maybe.push(rest);
bus.maybe!.push(num);
dyn.named.a = [none];
dyn.named.a.push(any1);
bus.emit(7);
console.log(said.splice(0));
dyn.handlers.splice(dyn.handlers.indexOf(any1), 1);
console.log(bus.handlers.length, bus.handlers.filter((h) => h === any1).length);

// With results, and one of several types.
type G = (a: string, b?: number) => string | number;
const gs: (G | string)[] = ["text"];
const loose: any = gs;
loose.push((a: any) => a + "!", (a: string) => a.length, (a: any, b: any) => b);
console.log(gs.map((g) => (typeof g === "string" ? g : g("abc", 2))));
const pair: any = [(x: any) => x * 2, "double"];
const [double, name] = pair as [(x: number) => number, string];
console.log(double(4), name, pair[0](5));
const table: any = { list: [(x: any) => x + 1], by: [[(x: any) => x + 2]] };
const typed = table as { list: ((x: number) => number)[]; by: ((x: number) => number)[][] };
console.log(typed.list[0](1), typed.by[0][0](1), table.list[0](2));

// In native code too.
let sum = 0;
const adders: ((n: number) => void)[] = [];
const grow = (list: any[], f: any) => list.push(f);
for (let i = 0; i < 3000; i++) {
  grow(adders, i % 2 ? (n: any) => (sum += n) : (n: number) => { sum += n * 2; });
  adders[i](1);
}
console.log(sum, adders.length);
