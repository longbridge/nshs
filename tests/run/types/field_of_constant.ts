// A field initialized with a module's constant has its widened type, and an
// empty array for `T[]` alone is a `never[]`.
class Socket {
  state = CONNECTING;
  readonly first = CONNECTING;
  open(): void {
    this.state = OPEN;
  }
}
const CONNECTING = 0;
const OPEN = 1;
const s = new Socket();
s.open();
console.log(s.state, s.first);

class Source<R = any> {
  constructor(readonly chunks: R[]) {}
}
function source<T>(chunks: T[]): Source<T> {
  return new Source(chunks);
}
console.log(source([]).chunks.length, source([1, 2]).chunks.length);
