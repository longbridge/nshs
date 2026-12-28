// `x as R` compiles in an instance with `R = never`, of which there is no
// value: it throws when it is reached.
class Queue<R = any> {
  readonly items: R[] = [];
  enqueue(item?: R): void {
    this.push(item as R);
  }
  private push(item: R): void {
    this.items.push(item);
  }
}
const none = new Queue<never>();
console.log(none.items.length);
try {
  none.enqueue();
} catch (e) {
  console.log(String(e));
}
const some = new Queue<unknown>();
some.enqueue(1);
some.enqueue();
console.log(some.items);
