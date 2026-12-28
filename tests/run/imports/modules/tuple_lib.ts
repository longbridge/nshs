// Mapped types over a tuple type parameter (`Promise.all`'s signature).
export interface Settled<T> {
  ok: boolean;
  value?: T;
}
export function all<T extends readonly unknown[] | []>(
  xs: T,
): Promise<{ -readonly [P in keyof T]: Awaited<T[P]> }> {
  return Promise.all(xs as readonly unknown[]) as Promise<any>;
}
export async function settle<T extends readonly unknown[] | []>(
  xs: T,
): Promise<{ -readonly [P in keyof T]: PromiseSettledResult<Awaited<T[P]>> }> {
  return (await Promise.allSettled(xs as readonly unknown[])) as any;
}
export function lens<T extends readonly unknown[] | []>(
  xs: T,
): { [P in keyof T]: number } {
  return xs.map(() => xs.length) as any;
}
export type Wrap<T extends readonly unknown[] | []> = { [P in keyof T]: { v: T[P] } };
