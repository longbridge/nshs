const n = 5; const m = n as number | string; console.log(m); const xs = [1]; for (const x of xs) console.log(x as string | number);
