// A base class is known when the program is compiled.
type Ctor = new (...args: any[]) => {};
function Mix<B extends Ctor>(Base: B) { return class extends Base { n = 1; }; }
class X {}
class Y {}
const all: Ctor[] = [X, Y];
class A extends Mix(all[0]) {}
class B extends all[1] {}
class C extends (Date.now() > 0 ? X : Y) {}
