// Where ways through loops, `switch`, `try` and labeled statements meet, only
// what holds on each of them is known.
declare function str(): string | undefined;
function doWhile(n: number) {
  let x: string | undefined;
  do {
    x = str();
    if (n > 1) continue;
    x = "a";
  } while (x.length > 2);
}
function afterDoWhile(n: number) {
  let x: string | undefined = "a";
  do {
    if (n > 1) {
      x = undefined;
      continue;
    }
    x = "a";
  } while (n < 3);
  return x.length;
}
function forOf(xs: string[]) {
  let x: string | undefined = undefined as string | undefined;
  if (x) return 0;
  for (const y of xs) x = y;
  return x.length;
}
function labeled(x: string | undefined) {
  out: {
    if (n0() > 1) break out;
    if (x === undefined) return 0;
  }
  return x.length;
}
declare function n0(): number;
function switched(k: number) {
  let x: string | undefined = "a";
  switch (k) {
    case 1:
      x = undefined;
      break;
    case 2:
      x = "b";
  }
  return x.length;
}
function fall(k: number, x: string | number) {
  switch (typeof x) {
    case "string":
      x = 1;
    case "number":
      return x.toFixed();
  }
  return k;
}
function fin(x: string | undefined) {
  x = "a";
  try {
    n0();
  } finally {
    x = str();
  }
  return x.length;
}
function finBreak(x: string | undefined) {
  x = "a";
  while (true) {
    try {
      if (n0() > 1) break;
    } finally {
      x = str();
    }
    x = "b";
  }
  return x.length;
}
function tryBreak(x: string | undefined) {
  while (true) {
    try {
      if (n0() > 1) break;
    } catch {}
  }
  return x.length;
}
function caught(x: string | undefined) {
  try {
    x = "a";
    n0();
  } catch {}
  return x.length;
}
function back(n: number | undefined) {
  n = 0;
  while (n < 3) {
    n = n + 1;
    if (n > 1) n = undefined;
  }
  return n;
}
function inner(x: string | null) {
  x = "a";
  for (let i = 0; i < 3; i++) {
    for (let j = 0; j < 3; j++) {
      x.length;
      if (j > 1) x = null;
    }
  }
  return x.length;
}
function unset(k: number) {
  let x: string;
  for (let i = 0; i < k; i++) x = "a";
  return x;
}
function unset2(k: number) {
  let x: string;
  try {
    x = "a";
    n0();
  } catch {}
  return x;
}
function unset3(k: number) {
  let x: string;
  switch (k) {
    case 1:
      x = "a";
      break;
    case 2:
      x = "b";
  }
  return x;
}
function other(a: { p?: string }) {
  a.p = "a";
  for (let i = 0; i < 3; i++) {
    if (i > 1) a.p = undefined;
  }
  return a.p.length;
}
function whole(a: { p?: string }) {
  a.p = "a";
  for (let i = 0; i < 3; i++) {
    if (i > 1) a = {};
  }
  return a.p.length;
}
function breaks(x: string | undefined) {
  if (!x) return 0;
  for (;;) {
    if (n0() > 1) {
      x = str();
      break;
    }
    if (n0() > 2) break;
  }
  return x.length;
}
