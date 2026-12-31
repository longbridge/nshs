// Objects put into typed arrays by code that has the arrays, or what holds
// them, as `any`.
interface Item {
  name: string;
  tags?: string[];
  size?: number;
}

const items: Item[] = [];
(items as any).push({ name: "a", extra: 1 }, JSON.parse('{"name":"b","tags":["x"]}'));
(items as any)[2] = { name: "c", size: 3 };
console.log(items.map((i) => `${i.name}${i.tags?.length ?? "-"}${i.size ?? "-"}`));

class Store {
  items: Item[] = [];
  private groups: { list: Item[] }[] = [];
  group(i: number): string {
    return this.groups[i].list.map((x) => x.name).join();
  }
}
const store = new Store();
const dyn: any = store;
dyn.items.push({ name: "d" });
dyn.items.unshift({ size: 1, name: "e" });
dyn.groups.push({ list: [{ name: "f" }] });
dyn.groups[0].list.push({ name: "g", tags: [] });
console.log(store.items.map((i) => i.name + (i.size ?? "")), store.group(0));

interface State {
  byId: Record<string, Item[]>;
  pairs: [Item, number][];
  lookup: Map<string, Item[]>;
  last?: { of: Item[] };
}
function fill(state: any) {
  state.byId.one = [{ name: "h" }];
  state.byId.one.push({ name: "i" });
  state.pairs.push([{ name: "j", size: 2 }, 4]);
  state.lookup.set("k", [{ name: "k" }]);
  state.lookup.get("k").push({ name: "l" });
  state.last = { of: [] };
  state.last.of.push({ name: "m" });
}
const state: State = { byId: {}, pairs: [], lookup: new Map() };
fill(state);
const [first, count] = state.pairs[0];
console.log(state.byId.one[1].name, first.name, first.size! + count);
console.log(state.lookup.get("k")!.map((i) => i.name), state.last?.of[0].name);
