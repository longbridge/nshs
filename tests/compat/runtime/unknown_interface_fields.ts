// A typed field viewed through `unknown` stays on the original object.
export {};
interface Strokes {
  lineWidth: unknown;
  dashed: unknown;
  stroke(): void;
}
interface Context {
  lineWidth: number;
  dashed: boolean;
  stroke(): void;
  fill(): void;
}
class Recorder implements Strokes {
  lineWidth = 1;
  dashed = false;
  n = 0;
  stroke() { this.n++; }
}
// The same interface can use accessors for one property and fields for another.
class Canvas {
  lineWidth = 3;
  pattern = "solid";
  get dashed() { return this.pattern === "dashes"; }
  set dashed(v: boolean) { this.pattern = v ? "dashes" : "solid"; }
  stroke() {}
}
const line = (cx: Strokes, width: unknown): void => {
  console.log(cx.lineWidth, cx.dashed);
  cx.lineWidth = width;
  cx.dashed = true;
  cx.stroke();
};
const recorder = new Recorder();
line(recorder, 2);
console.log(recorder.lineWidth, recorder.dashed, recorder.n);
const context: Context = { lineWidth: 4, dashed: false, stroke() {}, fill() {} };
const view: Strokes = context;
line(view, 5);
console.log(context.lineWidth, context.dashed);
context.lineWidth++;
console.log(view.lineWidth);
const canvas = new Canvas();
line(canvas, 7);
console.log(canvas.lineWidth, canvas.pattern);
