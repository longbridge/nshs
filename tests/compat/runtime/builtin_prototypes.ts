// The methods and accessors of built-in classes, read from their prototypes.

const timers = new Map<number, number>([[7, 42]]);
const next = Object.getPrototypeOf(timers.values()).next;
console.log(typeof next);
const values = timers.values();
console.log(JSON.stringify(Reflect.apply(next, values, [])), JSON.stringify(next.call(values)));
console.log(Object.getPrototypeOf(timers.keys()).next === Object.getPrototypeOf(timers.values()).next);
console.log(typeof Object.getPrototypeOf([1].values()).next, typeof Object.getPrototypeOf(new Set<number>().values()).next);

const size = Object.getOwnPropertyDescriptor(Map.prototype, "size")?.get;
console.log(typeof size, size?.call(timers), typeof Object.getOwnPropertyDescriptor(Map.prototype, "size")?.set);
console.log(typeof Object.getOwnPropertyDescriptor(Set.prototype, "size")?.get);
const methods = Object.getPrototypeOf(timers);
console.log(typeof methods.get, methods.get.call(timers, 7), methods.get === methods.get);
console.log(typeof Object.getPrototypeOf(/a/).exec, Object.getPrototypeOf(/a/).test.call(/b+/, "abbb"));
const slice = Object.getPrototypeOf(new Uint8Array(1)).slice;
console.log(typeof slice, slice.call(new Uint8Array([1, 2, 3]), 1).join());
console.log(typeof Object.getPrototypeOf(new Date()).getTime, Object.getPrototypeOf(new Date()).getTime.call(new Date(5)));
console.log(typeof Object.getPrototypeOf(timers).missing);

for (const f of [
  () => methods.get.call(new Set<number>(), 1),
  () => methods.get.call(undefined, 1),
  () => size?.call(new Set<number>()),
]) {
  try {
    console.log(f());
  } catch (e) {
    console.log((e as Error).name);
  }
}
const own = Object.getOwnPropertyNames(Map.prototype).filter((n) => n !== "getOrInsert" && n !== "getOrInsertComputed");
console.log(own.sort().join());
console.log(Object.getOwnPropertyNames(Set.prototype).includes("add"), "size" in Map.prototype, "sizes" in Map.prototype);
class Account {
  private total = 1;
  get balance(): number {
    return this.total;
  }
  set balance(x: number) {
    this.total = x;
  }
  close(): void {}
}
console.log(Object.getOwnPropertyNames(Account.prototype).join());
const balance = Object.getOwnPropertyDescriptor(Account.prototype, "balance");
const account = new Account();
balance?.set?.call(account, 5);
console.log(balance?.get?.call(account), balance?.enumerable, balance?.configurable);

// A prototype is no object of its class.
try {
  Object.getOwnPropertyDescriptor(Map.prototype, "size")?.get?.call(Map.prototype);
} catch (e) {
  console.log(e instanceof TypeError);
}
