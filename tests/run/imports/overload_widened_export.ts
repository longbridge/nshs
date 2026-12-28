import { signal } from "./modules/widened_overload.ts";
interface ViewRef { focus(): void; blur(): void }
const a = signal<ViewRef>();
console.log(a() === undefined);
a.set({ focus() {}, blur() {} }); console.log(typeof a());
