export {};
class A { n = 0; #v: number | null = 1; get v(): number | null { this.n++; return this.#v; } set v(x: number | null) { console.log("set", x); this.#v = x; } }
const a = new A(); a.v ??= 5; a.v ||= 6; a.v &&= 7; console.log(a.v, a.n);
const f = Object.freeze({ x: 1 as number | undefined }) as { x: number | undefined }; f.x ??= 2; console.log(f.x);
const y: any = Object.freeze({ x: 1 }); y.x ??= 2; const k = "x" as string; y[k] ??= 3; y[k] ||= 3; console.log(y);
const z: any = { get p() { return 1; }, set p(v: number) { console.log("setp", v); } }; z.p ??= 4; z["p"] ||= 4; console.log(z.p); z.p &&= 9;
let u: number | undefined; u ??= 3; u ??= 4; console.log(u); const r: Record<string, number> = {}; r["q"] ??= 1; r["q"] ??= 2; r.q ||= 3; console.log(r);
