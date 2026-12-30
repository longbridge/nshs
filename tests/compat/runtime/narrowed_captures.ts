// What a closure knows of a variable of the function it is made in holds in
// all of it, also where it first uses the variable in a condition.
function root<T>(f: (dispose: () => void) => T): T {
  return f(() => console.log("disposed"));
}
function run(f: () => void): void {
  f();
}

function first(turn: number): void {
  let stop: (() => void) | null = null;
  root((d: () => void): void => {
    stop = d;
    run(() => {
      if (turn === 4 && stop !== null) stop();
      if (turn === 3 || stop === null) console.log("other");
      else stop();
    });
  });
}
first(4);
first(3);

function deeper(go: number): void {
  let n: number | null = null;
  run(() => {
    n = 3;
    run(() => {
      run(() => {
        const next = go > 1 && n !== null ? n + 1 : 0;
        console.log(next, n);
        for (let i = 0; i < 2 && n !== null; i++) console.log(n + i);
      });
    });
  });
}
deeper(1);
deeper(2);
