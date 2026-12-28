// Enums as objects, with members computed at run time.
export {};
const n = "abc".length;
enum E {
  A = "abc".length,
  B = 1 << 2,
  C = A
}
console.log(E.A, E.B, E[3]);
enum F {
  X = 1,
  Y = X + E.A,
  Z = `q`.length,
  W = Z * 2
}
console.log(F.Y, F.Z, F.W, F[1], F[F.W]);
function loc(s: string) {
  enum L {
    P = 3,
    Q = P | 4
  }
  return L.Q + s.length;
}
console.log(loc("ab"));
enum G {
  P = "a",
  Q = `${P}-b`,
  R = P + "c"
}
console.log(G.Q, G.R);
{
  enum E {
    "a-b" = 1,
    c = `x`
  }
  console.log(E["a-b"], E.c, E[1]);
}
{
  const n = "abc".length;
  enum E {
    A = "abc".length,
    B = 1 << 2,
    C = A
  }
  console.log(E.A);
}
const w = "abcd";
enum A {
  X = w.length
}
namespace N {
  const q = "ab";
  export enum L9 {
    P = q.length,
    R = P * 2
  }
  export const z = q + w;
  console.log(z, q);
}
namespace M {
  export const y = N.L9.R;
  console.log(y);
}
console.log(A.X, N.L9, N.z, M.y, A);
