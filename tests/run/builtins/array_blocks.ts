// Methods that move or copy blocks of elements, for each way elements are
// stored, with elements of other types, a tuple, and old arrays that get new
// elements while the collector runs.
class Animal {
  constructor(public name: string) {}
}
class Dog extends Animal {
  constructor(name: string, public age: number) {
    super(name);
  }
}

function blocks<T>(a: T[], x: T, y: T): void {
  const show = (what: string, r: unknown) => console.log(what, r, a, a.length);
  show("unshift", a.unshift(x, y));
  show("unshift none", a.unshift());
  show("shift", a.shift());
  show("splice same", a.splice(1, 2, y, x));
  show("splice more", a.splice(1, 1, x, y, x, y));
  show("splice less", a.splice(-3, 2, x));
  show("splice out", a.splice(1, 2));
  show("splice in", a.splice(2, 0, y));
  show("splice end", a.splice(100, 5, x));
  show("splice all", a.splice(0));
  show("shift empty", a.shift());
  show("unshift empty", a.unshift(y));
  show("splice first", a.splice(0, 1, x, y));
  show("slice", a.slice());
  show("slice middle", a.slice(1, -0));
  show("slice from the end", a.slice(-1));
  show("slice none", a.slice(5, 9));
  show("concat", a.concat(a, x, [y, x]));
}

blocks<number>([1.5, 2.5, 3.5], 10, 20);
blocks<boolean>([true, false, true], false, true);
blocks<string>(["a", "b", "c"], "x", "y");
blocks<number | string>([1, "b", 3], "x", 20);
blocks<number | undefined>([1, undefined, 3], undefined, 20);
blocks<any>([1, "b", null], { x: 1 }, [2]);
blocks<Animal>([new Dog("rex", 3), new Animal("tom")], new Animal("x"), new Dog("y", 1));

// Dogs seen as animals.
const dogs: Dog[] = [new Dog("a", 1), new Dog("b", 2)];
const animals: readonly Animal[] = dogs;
const copy = animals.slice(1);
copy.push(new Animal("cat"));
console.log(copy, animals.concat(new Animal("cow")), dogs.length);

// A tuple seen as an array.
const more: [number, number, number] = [1, 2, 3];
const numbers: number[] = more;
console.log(numbers.shift(), numbers.slice(), numbers.splice(0, 1, 7), numbers);

// Old arrays with new elements.
const lists: { n: number }[][] = [];
for (let i = 0; i < 20; i++) {
  lists.push([]);
}
for (let round = 0; round < 3000; round++) {
  const list = lists[round % lists.length];
  list.unshift({ n: round });
  if (list.length > 40) {
    list.splice(10, 5, { n: -round });
    list.shift();
  }
  lists[(round * 7) % lists.length] = lists[(round * 7) % lists.length].slice().concat([{ n: 1 }]).slice(0, 60);
}
let sum = 0;
for (const list of lists) {
  for (const o of list) {
    sum += o.n;
  }
}
console.log(sum);

// Spread into array literals.
function spreads<T>(a: readonly T[], x: T): void {
  console.log([...a], [...a, x], [x, ...a], [...a, x, ...a, x, x], [...a.slice(1), ...a.slice(0, 1)]);
}
spreads([1.5, 2.5], 3);
spreads(["a", "b"], "c");
spreads<string | number>(["a", 1], true ? 2 : "c");
spreads<any>(["a", 1, null], { x: 1 });
spreads([{ n: 1 }, { n: 2 }], { n: 3 });
const wide: (number | string)[] = [...[1, 2], "x", ...["y"], ...[3, "z"]];
const original = [1, 2, 3];
const spread = [...original];
spread[0] = 9;
console.log(wide, original, spread, [...new Set(original), ...original, ..."ab"], [...copy, ...dogs].length);
