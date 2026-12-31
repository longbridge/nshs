// Fields of a class that have the names of methods of its base: they set these.
{
  class A {
    a() {
      return 2;
    }
    b() {
      return this.a();
    }
  }
  class B extends A {
    a = () => 1;
  }
  const b = new B();
  console.log(
    b.a(),
    (b as A).a(),
    b.b(),
    new A().b(),
    b,
    Object.keys(b),
    [b].map((x) => x.a()),
  );
  class C extends A {
    constructor(public a: () => number) {
      super();
    }
  }
  console.log(new C(() => 7).b(), new C(() => 8));
  class D extends A {
    a = () => super.a() + 10;
  }
  console.log(new D().b());
  abstract class E {
    abstract a(x: number): number;
    b() {
      return this.a(1);
    }
  }
  class F extends E {
    k = 4;
    a = (x: number) => x + this.k;
  }
  class G extends E {
    a(x: number) {
      return x * 100;
    }
  }
  console.log(
    [new F(), new G()].map((e) => e.b()),
    new F(),
  );
  class H extends A {
    n = 1;
    a: () => number;
    m = 2;
    constructor() {
      super();
      this.a = () => 9;
    }
  }
  console.log(new H().b(), new H());
}
{
  class View {
    log: string[] = [];
    constructor() {
      this.init();
    }
    init() {
      this.log.push("base");
    }
    onClick(e: { x: number }): void {
      this.log.push("b" + e.x);
    }
    click() {
      this.onClick({ x: 1 });
      return this.log;
    }
  }
  class Btn extends View {
    init = () => {
      this.log.push("btn");
    };
    onClick = (e: { x: number }) => {
      this.log.push("btn" + e.x);
    };
  }
  console.log(new Btn().click(), new View().click());
  class Btn2 extends View {
    onClick = (e: { x: number }): number => e.x;
  }
  class Btn3 extends View {
    onClick = (): void => {
      this.log.push("none");
    };
  }
  console.log(new Btn2().click(), new Btn3().click());
  class Btn4 extends Btn3 {
    onClick = () => {
      this.log.push("four");
    };
  }
  console.log(new Btn4().click());
  class Box<T> {
    constructor(public v: T) {}
    show(x: T): string {
      return "box" + x;
    }
    go() {
      return this.show(this.v);
    }
  }
  class NB extends Box<number> {
    show = (x: number) => "nb" + x.toFixed(1);
  }
  console.log(new NB(3).go(), new Box("s").go());
  abstract class Gen<T> {
    abstract make(): T;
    get() {
      return [this.make()];
    }
  }
  class GN extends Gen<{ a: number }> {
    make = () => ({ a: 1 });
  }
  console.log(new GN().get(), new GN().make().a);
  class Async {
    async load(): Promise<string> {
      return "a";
    }
    async run() {
      return (await this.load()) + "!";
    }
  }
  class A2 extends Async {
    load = async () => "b";
  }
  console.log(await new A2().run());
  const f = new Btn3().onClick;
  console.log(
    typeof f,
    "onClick" in new Btn(),
    Object.hasOwn(new Btn(), "onClick"),
    Object.hasOwn(new View(), "onClick"),
  );
  class Opt extends View {
    onClick = (e: { x: number }, more?: string) => {
      this.log.push(more ?? "no");
    };
  }
  const o = new Opt();
  o.onClick({ x: 1 }, "yes");
  console.log(o.log, o.click());
}
{
  abstract class A {
    abstract a: number;
    abstract readonly r: string;
    b() {
      return this.a + this.r;
    }
  }
  class B extends A {
    get a() {
      return 4;
    }
    get r() {
      return "r";
    }
  }
  class C extends A {
    a = 5;
    r = "s";
  }
  class D extends A {
    constructor(
      public a: number,
      readonly r: string,
    ) {
      super();
    }
  }
  console.log([new B(), new C(), new D(1, "z")].map((x) => x.b()));
}
