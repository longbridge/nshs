// `Promise<A> | Promise<B>` where the instances may also be used as one
// another: a method is that of the instance the object was made as.
class Hooks {
  allow(f: (s: string) => boolean | Promise<boolean>): any {
    const g: any = f;
    return g("x");
  }
}
const hooks: any = new Hooks();
hooks.allow(() => Promise.resolve(true)).then((v: any) => console.log("allow", v));

const texts = (): Promise<string | null> => Promise.resolve("t");
const flags = (): Promise<boolean> => Promise.resolve(false);
const names = (): Promise<string[]> => Promise.resolve(["n"]);
const opened: any = Promise.resolve<any>(true);
(opened as Promise<boolean>).then((v) => console.log("opened", v));
const reads = [flags(), texts(), names()];
for (const read of reads) read.catch((e) => console.log(String(e))).then((v) => console.log(v));
console.log(reads.filter((r) => typeof r.then === "function").length);
