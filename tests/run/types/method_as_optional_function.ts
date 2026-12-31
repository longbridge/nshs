// A method that does not fit an optional method of the interface is no
// `undefined` when it is read.
interface Counter {
  start(): number;
  step?(by: number): { by: string };
}
class Simple {
  start() {
    return 1;
  }
  step(by: number) {
    return by;
  }
}
function use(u: unknown) {
  const counter = u as Counter;
  console.log(counter.start());
  try {
    console.log(counter.step !== undefined);
  } catch (e) {
    console.log(String(e));
  }
}
use(new Simple());
