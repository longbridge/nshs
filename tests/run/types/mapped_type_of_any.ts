type Handlers<E> = { [K in keyof E & string as `on${Capitalize<K>}`]?: (data: E[K]) => void };
type Plain<E> = { [K in keyof E]?: (data: E[K]) => void };
type Rec<E> = Record<keyof E, number>;
const h: Handlers<any> = { onFoo: (d) => console.log("foo", d) };
h.onFoo?.(1);
const p: Plain<any> = { foo: (d) => console.log("plain", d) };
p.foo?.(2);
const r: Rec<any> = { a: 1 };
console.log(r.a);
function make<P, E>(name: string): (props: P & Handlers<E>) => void {
  return (props) => { console.log(name, Object.keys(props as object)); (props as any).onPick?.({ x: 1 }); };
}
make<{ a: number }, any>("n")({ a: 1, onPick: (e: any) => console.log(e.x) });
make<any, any>("m")({ a: 1, onPick: (e: any) => console.log(e.x) });
make<{ a: number }, { pick: { x: number } }>("k")({ a: 1, onPick: (e) => console.log(e.x) });
