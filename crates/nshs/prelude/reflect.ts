/**
 * The `Reflect` object: what operators and the functions of {@link Object} do
 * to an object, as functions that say whether they could.
 *
 * @remarks
 * There is no `receiver` (`get`, `set`) and no `newTarget` (`construct`):
 * they are of use with `Proxy` and changed prototypes only, which programs do
 * not have.
 *
 * @module
 */

/** Throws unless `o` is an object or a function. */
function __reflected(o: unknown, name: string): void {
  if (!Object.__isObject(o)) {
    throw new TypeError(`Reflect.${name} called on non-object`);
  }
}

/** The arguments `list`, an array or an object with a length. */
function __argumentList(list: any): any[] {
  if (Array.isArray(list)) return list;
  if (!Object.__isObject(list)) {
    throw new TypeError("CreateListFromArrayLike called on non-object");
  }
  const out: any[] = [];
  const length = Number(list.length);
  for (let i = 0; i < length; i++) out.push(list[i]);
  return out;
}

/** Whether property `key` of `o` can be given a value: it is no getter alone,
 * and `o` is not fixed (see `Object.freeze`). */
function __canSet(o: any, key: string | number | symbol): boolean {
  const name = __propertyName(key);
  const functions: any = __objectAccessor(o, name);
  if (functions !== undefined) return functions[1] !== undefined;
  if (`set#${name}` in o) return true;
  if (`get#${name}` in o) return false;
  const are = __attributes(o, name);
  return are < 0 ? Object.isExtensible(o) : (are & __WRITABLE) !== 0;
}

namespace Reflect {
  /** Calls `target` with `this` and the arguments given. */
  export function apply<T, A extends readonly any[], R>(
    target: (this: T, ...args: A) => R,
    thisArgument: T,
    argumentsList: Readonly<A>,
  ): R;
  /** Methods represented by their `call` and `apply` members, as on `Object.prototype`. */
  export function apply<T, A extends readonly unknown[], R>(
    target: { apply(thisArgument: T, argumentsList: A): R },
    thisArgument: T,
    argumentsList: Readonly<A>,
  ): R;
  export function apply(target: Function, thisArgument: any, argumentsList: any): any;
  export function apply(target: any, thisArgument: any, argumentsList: any): any {
    return target.apply(thisArgument, __argumentList(argumentsList));
  }

  /** `new target(...argumentsList)`. */
  export function construct<A extends readonly any[], R>(
    target: new (...args: A) => R,
    argumentsList: Readonly<A>,
  ): R;
  export function construct(target: Function, argumentsList: any): any;
  export function construct(target: any, argumentsList: any): any {
    return new target(...__argumentList(argumentsList));
  }

  /** As `Object.defineProperty`: whether it could. */
  export function defineProperty(target: object, propertyKey: string | number | symbol, attributes: PropertyDescriptor): boolean {
    __reflected(target, "defineProperty");
    return __define(target, propertyKey, attributes) === undefined;
  }

  /** `delete target[propertyKey]`: whether it could. */
  export function deleteProperty(target: object, propertyKey: string | number | symbol): boolean {
    __reflected(target, "deleteProperty");
    const are = __attributes(target, __propertyName(propertyKey));
    if (are < 0) return true;
    if ((are & __CONFIGURABLE) === 0) return false;
    const from: any = target;
    return delete from[propertyKey];
  }

  /** `target[propertyKey]`. */
  export function get<T extends object, P extends string | number | symbol>(
    target: T,
    propertyKey: P,
  ): P extends keyof T ? T[P] : any {
    __reflected(target, "get");
    const from: any = target;
    return from[propertyKey];
  }

  /** As `Object.getOwnPropertyDescriptor`. */
  export function getOwnPropertyDescriptor(target: object, propertyKey: string | number | symbol): PropertyDescriptor | undefined {
    __reflected(target, "getOwnPropertyDescriptor");
    return Object.getOwnPropertyDescriptor(target, propertyKey);
  }

  /** As `Object.getPrototypeOf`. */
  export function getPrototypeOf(target: object): any {
    __reflected(target, "getPrototypeOf");
    return Object.getPrototypeOf(target);
  }

  /** `propertyKey in target`. */
  export function has(target: object, propertyKey: string | number | symbol): boolean {
    __reflected(target, "has");
    const from: any = target;
    return propertyKey in from;
  }

  /** Whether `target` can get properties. */
  export function isExtensible(target: object): boolean {
    __reflected(target, "isExtensible");
    return Object.isExtensible(target);
  }

  /** The keys of the own properties of `target`: the names, then the symbols. */
  export function ownKeys(target: object): (string | symbol)[] {
    __reflected(target, "ownKeys");
    return [...Object.getOwnPropertyNames(target), ...Object.getOwnPropertySymbols(target)];
  }

  /** As `Object.preventExtensions`: whether it could. */
  export function preventExtensions(target: object): boolean {
    __reflected(target, "preventExtensions");
    Object.preventExtensions(target);
    return true;
  }

  /** `target[propertyKey] = value`: whether it could. */
  export function set<T extends object, P extends string | number | symbol>(
    target: T,
    propertyKey: P,
    value: P extends keyof T ? T[P] : any,
  ): boolean;
  export function set(target: object, propertyKey: string | number | symbol, value: any): boolean;
  export function set(target: any, propertyKey: any, value: any): boolean {
    __reflected(target, "set");
    if (!__canSet(target, propertyKey)) return false;
    target[propertyKey] = value;
    return true;
  }
}
