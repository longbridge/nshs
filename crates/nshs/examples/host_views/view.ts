import { post, onFrame, stage, upload } from "host:view";

let n = 0;
export function read(): number { return n; }

function draw(digit: number): void {
  n = n * 10 + digit;
  stage(n);
}

post(() => { Promise.resolve(1).then(draw); });
post(() => draw(2));
onFrame(() => draw(3));

export function send(end: number): number {
  const data = new Uint8Array([7, 2, 40, 11]);
  return upload(data.subarray(1, end));
}

// This handles a promise we own. It is not an unhandled rejection hook.
function afterFailure(p: Promise<number>, listener: (p: Promise<number>, reason: unknown) => void): void {
  p.catch(reason => post(() => listener(p, reason)));
}

export function reject(notify: boolean): void {
  const a = Promise.reject<number>(new Error("same"));
  const reason = new Error("same");
  const b = Promise.reject<number>(reason);
  a.catch(() => {});
  if (notify) {
    afterFailure(b, (promise, error) => {
      if (promise !== b || error !== reason) throw new Error("lost rejection identity");
      draw(4);
    });
  }
}

export function overrun(): void {
  post(() => {
    Promise.resolve(0).then(() => {
      stage(-1);
      for (let i = 0; i < 100000; ++i) n += 1;
      stage(n);
    });
    Promise.resolve(0).then(() => stage(-2));
  });
}
