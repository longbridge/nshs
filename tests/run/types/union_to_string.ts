// A member of a union (or a subclass's instance) that has a `toString()` is
// converted with it, as any object is.
class Url {
  constructor(readonly href: string) {}
  toString(): string {
    return this.href;
  }
}
class Local extends Url {
  port = 1;
}
class Plain {}
class Named extends Plain {
  toString(): string {
    return "named";
  }
}

const text = (input: string | Url): string => String(input);
const maybe = (input: Url | null | undefined): string => `${input}`;
const plain = (input: Plain): string => "" + input;
const any = (input: number | Plain): string => String(input);

console.log(text("a"), text(new Url("u")), text(new Local("l")));
console.log(maybe(new Url("m")), maybe(null), maybe(undefined));
console.log(plain(new Plain()), plain(new Named()));
console.log(any(1), any(new Named()), any(new Plain()));
