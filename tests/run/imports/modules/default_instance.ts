class Local {
  constructor(readonly prefix: string) {}
  join(a: string): string {
    return this.prefix + a;
  }
}
const prefix = "p/";
export default new Local(prefix);
