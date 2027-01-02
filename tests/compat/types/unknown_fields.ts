// nsh-core/nshs#50
interface Strokes {
  lineWidth: unknown;
  stroke(): void;
}
interface Context {
  lineWidth: number;
  stroke(): void;
  fill(): void;
}
class Recorder implements Strokes {
  lineWidth = 1;
  n = 0;
  stroke(): void {
    this.n++;
  }
}
const line = (cx: Strokes): void => {
  cx.lineWidth = 2;
  cx.stroke();
};
const recorder = new Recorder();
line(recorder);
console.log(recorder.lineWidth, recorder.n);

const context: Context = { lineWidth: 1, stroke() {}, fill() {} };
line(context);
console.log(context.lineWidth);

// Read and written through the interface, as the type each has.
interface W { value: unknown; label?: unknown; }
class Box2 { value = "s"; label = 3; }
const b = new Box2();
const show = (w: W): string => typeof w.value + ":" + String(w.value) + ":" + String(w.label);
console.log(show(b), show({ value: 3 }), show({ value: null, label: [1] }));
const setv = (w: W, v: unknown): void => { w.value = v; };
setv(b, "zz");
console.log(b.value.length);
const ws: W[] = [b, { value: true }];
console.log(ws.map(show).join());
interface N { value: number; }
const n: N = { value: 2 };
setv(n, 7);
console.log(n.value + 1);

const list: { value: number[] } = { value: [1] };
const view: W = list;
(view.value as number[]).push(2);
console.log(list.value.length, view.value === list.value);
export {};
