class Dirent$Impl { x = 1; }
export function connect(): number { return 1; }
export interface Dirent { x: number }
export function make(): Dirent { return new Dirent$Impl(); }
const defaultExport: { connect: typeof connect } = { connect };
export default defaultExport;
