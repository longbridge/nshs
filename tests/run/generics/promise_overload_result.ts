// The promise an overload declares, of the implementation's promise of a
// union.
class Key {
  constructor(readonly id: number) {}
}
interface Pair {
  a: Key;
  b: Key;
}
class Maker {
  make(kind: { pair: string }): Promise<Pair>;
  make(kind: { length: number }): Promise<Key>;
  async make(kind: { pair?: string; length?: number }): Promise<Pair | Key> {
    if (kind.pair !== undefined) return { a: new Key(1), b: new Key(2) };
    return new Key(kind.length ?? 0);
  }
}
async function run() {
  const m = new Maker();
  const k = await m.make({ length: 3 });
  const p = await m.make({ pair: "x" });
  console.log(k.id, p.a.id, p.b.id);
}
await run();
