// `this` of a function applied to a list of type `any`, and a list for
// parameters known from the function given before.
export {};
function area(this: { w: number }, h: number): number { return this.w * h; }
class Box {
  w = 2;
  scaled(n: number): number { return this.w * n; }
}
const wide = new Box();
wide.w = 5;
function applyAny(f: any, self: any, list: any): any { return f.apply(self, list); }
function callAny(f: any, self: any, list: any): any { return f.call(self, ...list); }
console.log(applyAny(area, { w: 3 }, [4]), callAny(area, { w: 3 }, [4]), callAny(area, { w: 3 }, new Set([6])));
console.log(applyAny(new Box().scaled, wide, [4]), callAny(new Box().scaled, wide, [4]));

function run<A extends readonly any[], R>(f: (...args: A) => R, args: Readonly<A>): R { return f(...args); }
function runMutable<A extends any[], R>(f: (...args: A) => R, args: A): R { return f(...args); }
const text: string = run((a: number, b: string) => b.repeat(a), [2, "ab"]);
const sum: number = runMutable((a: number, b: number) => a + b, [1, 2]);
console.log(text.length, text, sum + 1, run(() => "none", []));
