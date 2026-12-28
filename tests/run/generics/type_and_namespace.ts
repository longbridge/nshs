interface Foo { a: number }
namespace Foo { export function create(a: number): Foo { return { a }; } }
type Bar = { b: string };
namespace Bar { export const none: Bar = { b: "" }; }
console.log(Foo.create(3), Bar.none);
function app<A extends unknown[], T>(f: (...args: A) => T, ...args: A): T { return f(...args); }
console.log(app(() => 5), app((a: number, b: string) => a + b, 1, "x"));
interface Shape { area(): number }
namespace Shape { export interface Named extends Shape { name: string } export const unit: Named = { name: "u", area: () => 1 }; }
class Sq implements Shape { constructor(private s: number) {} area() { return this.s ** 2; } }
class Nm implements Shape.Named { name = "n"; area() { return 0; } }
console.log(new Sq(3).area(), Shape.unit.name, new Nm().name);
interface Conf { a: number }
const Conf = { make: (a: number): Conf => ({ a }) };
class CC implements Conf { a = 2; }
console.log(Conf.make(1), new CC().a);
type Id<T> = T | null; const Id = <T>(x: T): Id<T> => x; console.log(Id(4));
