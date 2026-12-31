// Methods that objects may be without, `m?(): T;`.
class A {
  v = 1;
  m?(): number;
  k?<T>(x: T): T;
  run() { return this.m?.() ?? -1; }
}
const a = new A();
console.log(a.run(), a, "m" in a);
a.m = () => 5;
console.log(a.run(), "m" in a);
a.k = (x) => x;
console.log(a.k?.(3));

// Those that subclasses have.
class B extends A { m() { return this.v + 7; } }
console.log(new B().run(), new B(), "m" in new B());
abstract class Page {
  log: string[] = [];
  onInit?(): void;
  onDone?(n: number): void;
  go() {
    this.onInit?.();
    if (this.onDone) this.onDone(3);
    return this.log;
  }
}
class Home extends Page { onInit() { this.log.push("init"); } }
class List extends Home {
  onInit() { super.onInit(); this.log.push("list"); }
  onDone(n: number) { this.log.push("done " + n); }
}
class Arrow extends Page { onDone = (n: number) => { this.log.push("arrow " + n); }; }
const pages: Page[] = [new Home(), new List(), new Arrow()];
for (const p of pages) console.log(p.go(), typeof p.onInit, typeof p.onDone);
