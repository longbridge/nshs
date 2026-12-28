export interface Signal<T> { (): T; set(v: T): void; update(f: (v: T) => T): void; }
export interface SignalOptions<T> { equals?: false | ((a: T, b: T) => boolean) }
class Cell<T> { constructor(public value: T, public eq: ((a: T, b: T) => boolean) | null) {} }
function equalsOf<T>(options?: SignalOptions<T>): ((a: T, b: T) => boolean) | null {
  if (options === undefined) return null; const eq = options.equals; if (eq === undefined || eq === false) return null; return eq; }
export function signal<T>(): Signal<T | undefined>;
export function signal<T>(value: T, options?: SignalOptions<T>): Signal<T>;
export function signal<T>(given?: T, options?: SignalOptions<T>): Signal<T> {
  const value = given as T;
  const cell = new Cell<T>(value, equalsOf<T>(options));
  const read = (): T => cell.value;
  read.set = (next: T): void => { cell.value = next; };
  read.update = (fn: (value: T) => T): void => { cell.value = fn(cell.value); };
  return read;
}
