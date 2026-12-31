// Optional members some classes have, as fields, methods or accessors.
interface Shape { area(): number; name?: string; onHit?: (x: number) => string; tags?: string[]; w?: Promise<number> }
class C1 { area() { return 1; } }
class C2 { area() { return 2; } name = "two"; onHit = (x: number) => "h" + x; }
class C3 { area() { return 3; } onHit(x: number) { return "m" + x; } get tags() { return ["t"]; } }
class C4 { area() { return 4; } onHit() { return "none"; } w = Promise.resolve(4); }
const c1 = new C1();
const extra: any = { name: "one", onHit: (x: number) => "e" + x, tags: ["a", "b"], w: Promise.resolve(8) };
Object.assign(c1, extra);
const all: Shape[] = [c1, new C2(), new C3(), new C4()];
async function main(all: Shape[]) {
  for (const s of all) {
    console.log(s.area(), s.name, s.onHit?.(1), s.tags, await s.w);
    const { onHit = (x: number) => "d" + x, name = "?" } = s;
    console.log(onHit(3), name);
  }
}
main(all).then(() => main(([new C3(), c1, new C4()] as unknown[]) as Shape[]));
