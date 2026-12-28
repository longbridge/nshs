// Type arguments inferred from optional generic parameters, and of a
// generic function from what it is applied to.
interface SignalOptions<T> {
  equals?: (a: T, b: T) => boolean;
  name?: string;
}
function eq<T>(options?: SignalOptions<T>): (a: T, b: T) => boolean {
  return options?.equals ?? ((a, b) => a === b);
}
function sig<T>(v: T, options?: SignalOptions<T>) {
  const q = eq(options);
  return () => q(v, v);
}
console.log(
  eq({ equals: (a: number, b: number) => a + 1 === b })(1, 2),
  sig(1)(),
  sig("a", { equals: (a, b) => a !== b })(),
);
function first<T>(xs?: T[] | null, or?: () => T): T | undefined {
  return xs?.[0] ?? or?.();
}
const maybe: string[] | undefined = Math.random() < 2 ? ["q"] : undefined;
console.log(
  first(maybe),
  first<number>(null, () => 3),
);

type FC<P> = (props: P) => string;
interface SP<T> {
  value: T;
  options: T[];
  onChange?: (v: T) => void;
}
function Segmented<T extends string>(p: SP<T>) {
  p.onChange?.(p.options[1]);
  return "seg" + p.value;
}
function List<R>(p: { items: R[]; render: (r: R) => string }) {
  return p.items.map(p.render).join();
}
function component<P>(c: FC<P>, props: P) {
  return c(props);
}
function element<P, R>(props: P, c: (props: P) => R): R {
  return c(props);
}
console.log(
  component(Segmented<"x" | "y">, {
    value: "x",
    options: ["x", "y"],
    onChange: (v) => console.log("to", v),
  }),
);
console.log(element({ value: "a", options: ["a", "b"] }, Segmented));
console.log(element({ items: [1, 2], render: (r: number) => "r" + r }, List));
console.log(component(List<number>, { items: [1, 2], render: (r) => "r" + r }));
