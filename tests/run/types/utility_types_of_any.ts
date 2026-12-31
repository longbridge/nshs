interface Shape { error: string; n?: number }
type Handler<P extends { error: unknown }> = (p: P) => void;
class Box<P extends { error: unknown; }> { h: Handler<P>[] = []; add(h: Handler<P>) { this.h.push(h); } run(p: P) { for (const h of this.h) h(p); } }
const b = new Box<any>(); b.add(({ error }) => console.log(error)); b.run({ error: "x" });
const part: Partial<any> = { a: 1 }; console.log(part);
const req: Required<any> = { a: 1 }; console.log(req);
const ro: Readonly<any> = { a: 1 }; console.log(ro);
const pk: Pick<any, "a"> = { a: 1 }; console.log(pk);
const om: Omit<any, "b"> = { a: 1 }; console.log(om);
const rt: ReturnType<any> = 3; console.log(rt);
const it: InstanceType<any> = new Date(0); console.log(it instanceof Date);
const cp: ConstructorParameters<any> = [1, "2"]; console.log(cp);
const nn: NonNullable<any> = 1; console.log(nn);
const ex: Extract<any, string> = "a"; console.log(ex);
const aw: Awaited<any> = 4; console.log(aw);
const kk: keyof any = "z"; console.log(kk);
const vv: any["x"] = 9; console.log(vv);
function withDefault<T extends object, K extends keyof T>(t: T, k: K, f: (v: T[K]) => void) { f(t[k]); }
withDefault({ a: 1 } as any, "a", (v) => console.log(v));
class Comp<Props extends { onPress?: (e: { x: number }) => void }> { constructor(public props: Props) {} fire(f: NonNullable<Props["onPress"]>) { f({ x: 1 }); } }
new Comp<any>({}).fire((e: any) => console.log(e.x));
type Render<T extends Record<string, unknown>> = (p: T["a"], q: Partial<T>) => void;
const r: Render<any> = (p, q) => console.log(p, q.a); r(1, { a: 2 });

function logged<F extends (...args: any[]) => any>(f: F): (...args: Parameters<F>) => void {
  return (...args) => console.log(f(...args));
}
const plusOne: any = (x: number) => x + 1;
logged(plusOne)(1);
