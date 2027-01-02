type Pair = { a?: number; b?: number };
type Key = keyof Pair;
function use(n: number): void {}
function check(obj: Pair, key: Key, other: Key) {
  if (obj[key] !== undefined) {
    use(obj[other]);
    {
      const key = other;
      use(obj[key]);
    }
    {
      const obj: Pair = {};
      use(obj[key]);
    }
    key = other;
    use(obj[key]);
  }
  if (obj[key] !== undefined) {
    obj = {};
    use(obj[key]);
  }
  if (obj[key] !== undefined) {
    obj.a = undefined;
    use(obj[key]);
  }
  if (obj[key] !== undefined) {
    obj[other] = undefined;
    use(obj[key]);
  }
  if (obj[key] !== undefined) {
    delete obj[key];
    use(obj[key]);
  }
  use(obj[key]);
}
function reset(mixed: { a?: number; b?: string }, key: Key) {
  if (typeof mixed[key] === "number") {
    mixed[key] = undefined;
    use(mixed[key]);
  }
}
function byKey(obj: Record<string, number | undefined>, key: string) {
  if (obj[key] !== undefined) {
    obj[key] = undefined;
    use(obj[key]);
  }
}
function afterLoop(o: { x: number; [k: string]: number | undefined }): number {
  if (o.a === undefined) return 0;
  for (let i = 0; i < 1; i++, o.a = undefined) {}
  return o.a;
}
