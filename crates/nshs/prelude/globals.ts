// What the global object has for programs that use it as a value: the driver
// (its `globals`) writes the calls of these functions.

/** Gives the global object `name`, a variable: its bare name reads this. */
function __globalValue(name: string, value: any, enumerable: boolean): void {
  __objectDefine(__globalObject, name, value, undefined, undefined, i32(enumerable ? 2 : 0));
}

/** The first value of the global constant `name`, which the program may
 * replace. */
function __globalInit<T>(name: string, value: T, enumerable: boolean): T {
  __globalValue(name, value, enumerable);
  return value;
}

/** Gives the global object `name`, which `read` gives. One that `write` does
 * not set is not to be replaced: what uses its bare name would not see it. */
function __globalAccess(name: string, read: () => any, write: ((value: any) => void) | undefined, enumerable: boolean): void {
  const refuse = (_: any): void => {
    throw new TypeError(`cannot assign to \`${name}\` of the global object: the program was compiled without a variable for it`);
  };
  __objectDefine(__globalObject, name, undefined, read, write ?? refuse, i32(enumerable ? 3 : 1));
}

/** Gives the global object `names`, whose values the program has not (but
 * maybe the one it goes on from). */
function __globalNames(names: string[]): void {
  for (const name of names) {
    if (name in __globalObject) {
      continue;
    }
    const read = (): any => {
      throw new TypeError(`\`${name}\` is read of the global object by a name the program does not contain`);
    };
    __globalAccess(name, read, undefined, false);
  }
}
