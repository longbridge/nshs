// A function's result type named before the function is checked.
export {};
function make() { const now = () => Date.now(); return { now, s: () => JSON.stringify([1]) }; }
let shared: ReturnType<typeof make> | null = null;
const get = () => (shared ??= make());
console.log(get().now() > 0, get().s());
