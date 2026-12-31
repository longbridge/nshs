// Functions put on the object of a class later, called through an interface.
class A { x = 1; }
interface I { x: number; cb?: () => number; o?: { deep: string[] }; m?(s: string): string }
const a = new A();
Object.assign(a, { cb: () => 5, o: { deep: ["q"] }, m: (s: string) => s + "!" });
const i: I = a;
console.log(i.cb?.(), i.cb !== undefined);

console.log(i.m?.("z"), i.m !== undefined);
