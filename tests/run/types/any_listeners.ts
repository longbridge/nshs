// Listeners called through any with an event whose properties nothing else
// reads.
interface Ev {
  type: string;
  detail: { id: number };
  stop(): void;
}
const ls: any[] = [];
function on(l: any) {
  ls.push(l);
}
function emit(e: Ev) {
  for (const l of ls) l(e);
}
on((e: Ev) => console.log("got", e.type));
on((e: { extra?: string }) => console.log("x", e.extra));
on((e: { type: string; more?: number }) => console.log(e.type, e.more, e));
on(() => console.log("none"));
emit({ type: "t", detail: { id: 1 }, stop() {} });
const p: any = { type: "p", unread: 5 };
for (const l of ls) l(p);
