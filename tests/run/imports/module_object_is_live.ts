// The namespace of a module as a value is one object, whose variables are those of the module.
import * as a from "./modules/counter"; const x: any = a; a.inc(); console.log(x.count, a.count, x === a, x.k === a.k, x.default); const t: { count: number } = a; a.inc(); console.log(t.count, Object.keys(x)); const b = await import("./modules/counter"); a.inc(); console.log(b.count, (b as any) === x);
{
  const y: any = a;
  const o = { a };
  console.log(y === a, (o.a as any) === x);
}
