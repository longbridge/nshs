class Record {
  constructor(id, flags, x, y, next) {
    this.id = id;
    this.flags = flags;
    this.x = x;
    this.y = y;
    this.next = next;
  }
}

const N = 500000;
const items = [];
let prev = null;
for (let i = 0; i < N; i++) {
  const r = new Record(i, i & 255, i * 0.5, i * 0.25, prev);
  items.push(r);
  prev = r;
}

let sum = 0;
for (let i = 0; i < items.length; i++) {
  const r = items[i];
  sum += r.id + r.flags + Math.trunc(r.x) + Math.trunc(r.y);
}
console.log(`${items.length} ${sum}`);
