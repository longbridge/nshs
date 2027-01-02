// Each link is a new promise, with a reaction even when there is no handler.
const p = Promise.resolve(7);
const a = p.then();
const b = p.catch();
const c = p.finally();
console.log(a === p, b === p, c === p, a === p.then());
a.then((x) => console.log("then", x));
b.then((x) => console.log("catch", x));
c.then((x) => console.log("finally", x));
p.then<string>().then((x) => console.log("explicit", x));
p.then((x) => console.log("direct", x));

// Missing arguments can have effects. Evaluate the receiver and both
// arguments once, in order, even when the other handler is present.
function source(): Promise<number> {
  console.log("source");
  return p;
}
function missing(label: string): undefined {
  console.log(label);
  return undefined;
}
function absent(): null {
  console.log("null");
  return null;
}
source().then(missing("first"), absent()).then((x) => console.log("both", x));
p.then((x) => x + 1, missing("second")).then((x) => console.log("mixed", x));
p.catch(missing("catch")).finally(absent()).then((x) => console.log("pass", x));

const error = new Error("rejected");
const bad = Promise.reject<number>(error);
bad.then(null, missing("reject")).catch((e) => console.log("rejected", e === error));
bad.catch(null).finally(undefined).catch((e) => console.log("reason", e === error));
bad.then(absent(), () => 9).then((x) => console.log("recovered", x));

// A local named undefined cannot supply a missing rejection handler.
function shadow(undefined: () => number): void {
  bad.then((x) => x, null).catch((e) => console.log("shadow", e === error));
}
shadow(() => 0);
