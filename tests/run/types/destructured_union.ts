// Variables destructured from a discriminated union narrow one another.
type Read<T> = { done: false; value: T } | { done: true; value?: T };
type Shape = { kind: "circle"; size: number } | { kind: "name"; size: string } | { kind: "none"; size: null };

async function all<T>(read: () => Promise<Read<T>>): Promise<T[]> {
  const out: T[] = [];
  for (;;) {
    const { done, value } = await read();
    if (done) break;
    out.push(value);
  }
  return out;
}

function text({ kind, size }: Shape): string {
  switch (kind) {
    case "circle":
      return size.toFixed(1);
    case "name":
      return size.toUpperCase();
    default:
      return String(size);
  }
}

function renamed(s: Shape): string {
  const { kind: k, size: v } = s;
  if (k === "circle") return (v * 2).toString();
  if (k !== "name") return "none";
  return v.trim();
}

const queue: Read<number>[] = [{ done: false, value: 1 }, { done: false, value: 2 }, { done: true }];
console.log(await all(async () => queue.shift()!));
console.log(text({ kind: "circle", size: 2 }), text({ kind: "name", size: "ab" }), text({ kind: "none", size: null }));
console.log(renamed({ kind: "circle", size: 2 }), renamed({ kind: "name", size: " x " }), renamed({ kind: "none", size: null }));
