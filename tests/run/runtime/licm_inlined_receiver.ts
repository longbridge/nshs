// The receiver of a method inlined in a loop is an object only where the loop
// has checked it: its fields may not be read ahead of that.
class A {
  a = 1;
  m(k: number): number {
    return k + this.a;
  }
}
class Count {
  n = 0;
  add(k: number): void {
    this.n += k;
  }
}

function tested(x: A | undefined, n: number): number {
  let t = 0;
  for (let i = 0; i < n; i++) {
    if (x instanceof A) t += x.m(i);
    else t += 2;
  }
  return t;
}

function truthy(x: A | null, n: number): number {
  let t = 0;
  for (let i = 0; i < n; i++) {
    if (x) t += x.m(i);
  }
  return t;
}

function optional(x: A | undefined, n: number): number {
  let t = 0;
  for (let i = 0; i < n; i++) t += x?.m(i) ?? 3;
  return t;
}

function late(x: A, n: number, from: number): number {
  let t = 0;
  for (let i = 0; i < n; i++) {
    if (i >= from) t += x.m(i);
  }
  return t;
}

function nested(x: A | undefined, n: number): number {
  let t = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (x instanceof A) t += x.m(j);
    }
  }
  return t;
}

function writes(c: Count | undefined, n: number): number {
  for (let i = 0; i < n; i++) {
    if (c instanceof Count) c.add(i);
  }
  return c === undefined ? -1 : c.n;
}

const missing: A[] = [];
console.log(tested(new A(), 3), tested(undefined, 3));
console.log(truthy(new A(), 3), truthy(null, 3));
console.log(optional(new A(), 3), optional(undefined, 3));
console.log(late(new A(), 3, 1), late(missing[0], 3, 9));
console.log(nested(new A(), 3), nested(undefined, 3));
console.log(writes(new Count(), 4), writes(undefined, 4));
let message = "";
try {
  late(missing[0], 3, 1);
} catch (e) {
  message = (e as Error).name;
}
console.log(message);
