// JSON.stringify writes the getters an object has itself, not those of its
// class, in the order of its properties.
const o = {
  b: 1,
  get a() {
    return this.b + 1;
  },
  c: "x",
  get d() {
    return [1];
  },
};
console.log(JSON.stringify(o));
const p: any = { z: 1 };
Object.defineProperty(p, "y", {
  get() {
    return 5;
  },
  enumerable: true,
});
Object.defineProperty(p, "hid", { value: 3 });
p.x = 2;
console.log(JSON.stringify(p), Object.keys(p));
class C {
  v = 1;
  get w() {
    return 2;
  }
}
console.log(JSON.stringify(new C()), Object.keys(new C()));
interface Bounds {
  x: number;
  size: number;
  name?: string;
}
class Acc {
  get size() {
    return 1;
  }
  get name() {
    return "n";
  }
}
console.log(new Acc().size);
const b = JSON.parse('{"x":1,"size":2}') as Bounds;
console.log(b.size, b);
const oo = { s: 1, n: 2, b: true, o: { z: 1, a: 2 }, a: "a", num: 3 };
console.log(JSON.stringify(oo));
console.log(
  JSON.stringify({
    get g() {
      return 1;
    },
    a: 2,
  }),
);
interface Opt {
  a?: number;
  b?: string;
  c: number;
}
const q: Opt = { c: 1 };
console.log(Object.keys(q), JSON.stringify(q));
for (const k in q) console.log(k);
const q2: Opt = { c: 1, b: undefined };
console.log(Object.keys(q2), "a" in q2, "b" in q2);
q.a = 5;
console.log(Object.keys(q), Object.entries(q));
function mk(o: Opt) {
  return { ...o, z: 1 };
}
console.log(Object.keys(mk({ c: 3 })), mk({ c: 3, a: 1 }));
console.log(Object.values(q), Object.entries({ c: 1 } as Opt));
console.log(q);
console.log(
  JSON.stringify(
    {
      x: {
        get y() {
          return {
            get z() {
              return 1;
            },
          };
        },
      },
    },
    null,
    1,
  ),
);
