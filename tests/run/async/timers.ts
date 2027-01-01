const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
// t150 is started first and due last: the gap to t10 is wide enough that a
// slow start of t10 (debug build, `gc_stress`, a loaded machine) cannot make
// t150 due first (deadlines are taken when each timer starts, as in Node).
setTimeout(() => console.log("t150"), 150);
setTimeout(() => console.log("t0"), 0);
setTimeout(() => console.log("t10"), 10);
const id = setTimeout(() => console.log("never"), 5);
clearTimeout(id);
Promise.resolve().then(() => console.log("micro"));

function ticks(): Promise<number> {
  return new Promise<number>((resolve) => {
    let n = 0;
    const iv = setInterval(() => {
      n++;
      console.log("tick", n);
      if (n === 3) {
        clearInterval(iv);
        resolve(n);
      }
    }, 2);
  });
}

const handler = { count: 1, bump: () => { handler.count++; } };
handler.bump();
console.log("count", handler.count);

async function main() {
  await sleep(200);
  console.log("woke");
  setTimeout(() => {
    console.log("nested");
    Promise.resolve().then(() => console.log("micro2"));
  }, 1);
  setTimeout(() => console.log("after"), 1);
  await sleep(20);
  console.log("ticks", await ticks());
  const start = Date.now();
  await sleep(25);
  console.log("slept", Date.now() - start >= 20);
}
main();
console.log("sync");
