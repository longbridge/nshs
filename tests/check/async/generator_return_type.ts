const g1 = function* (): number {
  yield 1;
};
const g2 = async function* (): Generator<number> {
  yield 1;
};
