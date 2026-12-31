// Members a generic class has from one that is not generic, of objects used
// as another instance.
abstract class Node0 {
  label: string | undefined;
  size = 0;
  kids: string[] = [];
  abstract show(): string;
  twice(): string {
    return this.show() + this.show();
  }
}
class Leaf<T> extends Node0 {
  constructor(public value: T, label?: string) {
    super();
    if (label !== undefined) {
      this.label = label;
    }
  }
  show(): string {
    return `<${typeof this.value} ${String(this.value)}>`;
  }
}
class Deep<T> extends Leaf<T> {
  show(): string {
    return `deep ${super.show()}`;
  }
}
type Any = string | number | boolean | null;
const leaves: Leaf<Any>[] = [new Leaf(1.5, "one"), new Leaf("s"), new Deep(true, "d"), new Leaf<Any>(null)];
for (const l of leaves) {
  l.size++;
  l.size += 2;
  l.kids.push(`kid of ${l.label ?? "none"}`);
  console.log(l.show(), l.twice(), l.label?.length, l.size, l.kids.join());
  l.label = "set";
  console.log(l.label);
}
const one: Leaf<Any> = new Leaf(2.5);
console.log(one.show(), one.label, one.kids.length);
function shown(l: Leaf<Any> | undefined): string {
  return l?.show() ?? "nothing";
}
console.log(shown(new Leaf(3)), shown(undefined), shown(new Leaf("t")));
