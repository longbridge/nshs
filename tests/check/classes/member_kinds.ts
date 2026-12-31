class A {
  a = 1;
  get g() {
    return 2;
  }
  m() {
    return 2;
  }
}
class B extends A {
  a() {
    return 2;
  }
}
class C extends A {
  g() {
    return 1;
  }
}
class D extends A {
  get m() {
    return () => 5;
  }
}
class E extends A {
  g = 5;
}
class F extends A {
  get a() {
    return 5;
  }
}
