// SharedArrayBuffer and Atomics: a program is one thread.
const s = new SharedArrayBuffer(8); const i = new Int32Array(s); console.log(Atomics.add(i, 0, 5), Atomics.load(i, 0), Atomics.compareExchange(i, 0, 5, 9), i[0], Atomics.or(i, 0, 6), i[0], s.slice(0, 2).byteLength, s instanceof SharedArrayBuffer);
