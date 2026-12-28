// An interface's value as an interface extending it: the members it adds
// are looked for when used.
interface Beast {
  name: string;
}
interface Cat extends Beast {
  purr: number;
  meow(n: number): string;
  f: (n: number) => string;
}
function asCat(b: Beast) {
  const c = b as Cat;
  return c.purr + c.meow(2) + c.f(1);
}
class C1 implements Cat {
  name = "c1";
  purr = 5;
  meow(n: number) {
    return "m" + n;
  }
  f = (n: number) => "f" + n;
}
console.log(asCat(new C1()));
const lit: Cat = {
  name: "c",
  purr: 4,
  meow: (n) => "l" + n,
  f(n) {
    return "F" + n;
  },
};
console.log(asCat(lit));
try {
  console.log(asCat({ name: "no" }));
} catch (e) {
  console.log(e instanceof TypeError);
}
