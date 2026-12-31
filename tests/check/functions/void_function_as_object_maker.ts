// A function without a result is none that makes objects, however often it is
// used as one.
const act: () => void = () => {};
const first: (id: number) => object = act;
const second: (id: number) => object = act;

function register(make: (id: number) => object): void {
  make(1);
}
register(act);

// One of any result is.
const any: (id: number) => unknown = act;
console.log(any(1));
