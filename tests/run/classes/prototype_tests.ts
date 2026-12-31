// What a program finds through prototypes: whether they have a method, and
// the constructors of values.
{
  class A {
    m() {
      return 2;
    }
    get g() {
      return 1;
    }
    static s() {}
  }
  const a = new A();
  console.log(
    typeof A.prototype.m,
    typeof A.s,
    typeof (A.prototype as any).m,
    typeof a.m,
    "m" in A.prototype,
    "m" in a,
    "zz" in A.prototype,
    typeof (A.prototype as any).zz,
  );
  console.log(
    typeof Array.prototype.map,
    typeof String.prototype.at,
    typeof Promise.prototype.finally,
    typeof (Array.prototype as any).nope,
    typeof Map.prototype.get,
    "at" in Array.prototype,
    "nope" in Array.prototype,
    typeof Object.prototype.hasOwnProperty,
    typeof Object.groupBy,
    typeof (Object as any).nope,
    typeof Math.max,
    typeof (Math as any).zz,
  );
  if (!Array.prototype.at) console.log("polyfill");
  if (typeof Array.prototype.findLast !== "function") console.log("polyfill 2");
  if (!("flat" in Array.prototype)) console.log("polyfill 3");
  if (!String.prototype.padStart) console.log("p4");
  if (!Object.entries) console.log("p5");
}
{
  const t = (x: any) =>
    [
      x.constructor === Number,
      x.constructor === String,
      x.constructor === Boolean,
      x.constructor === Array,
      x.constructor === Object,
      x.constructor.name,
    ].join();
  console.log(
    t(5),
    t("a"),
    t(true),
    t([]),
    t({}),
    t(1.5),
    t(new Date()),
    t(1n),
    t(Symbol()),
    t(() => 1),
    t(/a/),
  );
  const n = 5,
    s = "a",
    b = false;
  console.log(
    n.constructor === Number,
    s.constructor === String,
    b.constructor === Boolean,
    [].constructor === Array,
    n.constructor.name,
    (5).constructor === Number,
  );
  class A {}
  const a: object = new A();
  console.log(
    a.constructor === A,
    (a as any).constructor === A,
    a.constructor.name,
    new Map().constructor === Map,
    (new Map() as any).constructor === Map,
    (new Map() as any).constructor === Set,
  );
}
{
  const x: any = 5;
  const c: any = x.constructor;
  console.log(
    c === Number,
    x.constructor === Number,
    x.constructor == Number,
    (5).constructor === Number,
    Number === x.constructor,
  );
}
