// Objects with a length and elements; elements deleted.

// Array like param.
{
  function sum(a: ArrayLike<number>) { let t = 0; for (let i = 0; i < a.length; i++) t += a[i]; return t; } console.log(sum([1, 2, 3]), sum(new Uint8Array([4, 5])), sum({ length: 2, 0: 7, 1: 8 }));
}

// Array like of string.
{
  const s: ArrayLike<string> = "abc"; console.log(s.length, s[1], Array.from(s)); const g: ArrayLike<string> = ["x", "y"]; console.log(Array.from(g, (x, i) => x + i));
}

// Array like generic.
{
  function last<T>(a: ArrayLike<T>): T | undefined { return a.length > 0 ? a[a.length - 1] : undefined; } console.log(last([1, 2]), last("xyz"));
}

// Array like empty argument.
{
  function last<T>(a: ArrayLike<T>): T | undefined { return a[a.length - 1]; } console.log(last<number>([]), last<string>(["p"]));
}

// Array from.
{
  console.log(Array.from({ length: 2, 0: "a", 1: "b" }), Array.from({ length: 3 }), Array.from({ length: 2 }, (_, i) => i * 2), Array.from({ length: 2, 0: 5 } as any)); const o: any = { length: 1, 0: "q" }; console.log(Array.from(o));
}

// Delete element.
{
  const a: (number | undefined)[] = [1, 2, 3]; delete a[1]; console.log(a[1], a.length); const i = 0; delete a[i]; console.log(a[0]); const s: any[] = ["a", "b"]; delete s[5]; console.log(s); delete (s as any)["0"]; console.log(s[0], s.length);
}
