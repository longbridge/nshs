// Members whose types are their own.
class Bad {
  a: Bad["b"];
  b: Bad["a"];
  constructor() {
    this.a = 1;
    this.b = 2;
  }
}
class Bad2 {
  a: Bad2["zz"] = 1;
}
