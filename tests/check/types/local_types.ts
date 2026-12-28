// Types declared in blocks are not visible outside, and are checked as others.
function f() {
  interface P {
    x: number;
  }
  const p: P = { x: 1 };
  const w: P = { x: "s" };
  class A {
    a = 1;
  }
  const q: A = p;
  return q;
}
{
  interface P {
    y: number;
  }
}
const z: P = 1;
{
  class Twice {}
  class Twice {}
}
f();
