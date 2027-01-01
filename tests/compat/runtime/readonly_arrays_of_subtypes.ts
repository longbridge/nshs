// A read-only array as one of a supertype's, also for a function's parameter.
export {};
type Box = { x: number };
type Pane = { x: number; pane: number };
const sum = (boxes: readonly Box[], more?: number): number => boxes.reduce((a, b) => a + b.x, more ?? 0);
const plain = (boxes: readonly Box[]): number => boxes.length;
const use = (f: (panes: readonly Pane[]) => number): number => f([{ x: 5, pane: 1 }]);
const panes: readonly Pane[] = [{ x: 1, pane: 2 }, { x: 3, pane: 4 }];
console.log(use(sum), use(plain), sum(panes), sum(panes, 10));
const first: Box | undefined = (panes as readonly Box[])[0];
console.log(first === panes[0]);
const wide: readonly (number | string)[] = panes.map((p) => p.x) as readonly number[];
console.log(wide.includes(3), wide.join());
