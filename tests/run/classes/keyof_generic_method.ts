// Types and values read by `keyof` of a class with generic methods, and one
// that may give itself.
{
  class P {
    x: number = 1;
    y: string = "q";
    get<K extends keyof P>(k: K): P[K] {
      return this[k];
    }
    n(): number {
      return 1;
    }
  }
  const p = new P();
  const x: number = p.get("x");
  const y: string = p.get("y");
  console.log(x, y.length);
  type G = P["x"];
  const g: G = 3;
  console.log(g, p.get("n").call(p));
}
{
  class P {
    x = 1;
    m(v: any) {}
    g<K extends keyof P>(k: K): number {
      return 1;
    }
    pick(k: keyof P) {
      return this[k];
    }
  }
  const p = new P();
  console.log(p.pick("x"), typeof p.pick("pick"));
}
