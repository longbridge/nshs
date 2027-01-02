// nsh-core/nshs#62
function resource<S, T>(source: () => S | false | null | undefined, read: (s: S) => T): T | undefined {
  const s = source();
  return s ? read(s) : undefined;
}
const visible = (): boolean => true;
const active = (): string | null => "life";
console.log(resource(() => visible() && active() && `${active()}#1`, (s) => s.split("#")[0]));
export {};

const count = (): number => 0;
const label = visible() && "x";
const shown: false | string = visible() && active()!.length > 3 && "long";
const none: string | number | false | null = visible() && active() && count() && "never";
console.log(label, shown, none);
const width = (n?: number): number | false | undefined => n !== undefined && n > 0 && n;
console.log(width(), width(0), width(2));
