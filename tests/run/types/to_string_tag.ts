// `[Symbol.toStringTag]` in every conversion to a string.
class Tee {
  get [Symbol.toStringTag](): string {
    return "Tee";
  }
}
class Failure extends Error {
  get [Symbol.toStringTag](): string {
    return "Failure";
  }
}
const tag = (o: unknown): string => Object.prototype.toString.call(o);
const u: unknown = new Tee();
const a: any = new Tee();
console.log(String(u), `${a}`, `${new Tee()}`, tag(u), tag(a));
console.log(String(new Failure("m")), tag(new Failure("m")));
console.log(tag([]), tag(null), tag(undefined), tag(new Map()), tag(() => 1), tag({}), tag("s"), tag(1));
