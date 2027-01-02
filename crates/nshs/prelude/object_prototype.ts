/** The shared signature of `hasOwnProperty` and `propertyIsEnumerable`. */
interface __HasOwnProperty {
  call(o: unknown, key: string | number | symbol): boolean;
  apply(o: unknown, args: [string | number | symbol]): boolean;
}

interface __ObjectToString {
  call(o: unknown): string;
  apply(o: unknown, args: []): string;
}

interface __IsPrototypeOf {
  call(prototype: unknown, o: unknown): boolean;
  apply(prototype: unknown, args: [unknown]): boolean;
}

interface __ObjectValueOf {
  call(o: any): any;
  apply(o: Object, args: []): Object;
}

interface __ObjectPrototype {
  readonly hasOwnProperty: __HasOwnProperty;
  readonly propertyIsEnumerable: __HasOwnProperty;
  readonly isPrototypeOf: __IsPrototypeOf;
  readonly valueOf: __ObjectValueOf;
  readonly toString: __ObjectToString;
}

namespace Object {
  /** The prototype of objects: its methods through `call`, `apply` or `Reflect.apply`. */
  export const prototype: __ObjectPrototype = {
    hasOwnProperty: {
      call(o: unknown, key: string | number | symbol): boolean {
        return __hasOwnProperty(o, key);
      },
      apply(o: unknown, args: [string | number | symbol]): boolean {
        return __hasOwnProperty(o, args[0]);
      },
    },
    propertyIsEnumerable: {
      call(o: unknown, key: string | number | symbol): boolean {
        return __isEnumerable(o, key);
      },
      apply(o: unknown, args: [string | number | symbol]): boolean {
        return __isEnumerable(o, args[0]);
      },
    },
    isPrototypeOf: {
      call(prototype: unknown, o: unknown): boolean {
        if (o === null || (typeof o !== "object" && typeof o !== "function")) {
          return false;
        }
        let of: unknown = __above(o);
        while (of !== null && of !== prototype) {
          of = __above(of);
        }
        return of !== null;
      },
      apply(prototype: unknown, args: [unknown]): boolean {
        return Object.prototype.isPrototypeOf.call(prototype, args[0]);
      },
    },
    valueOf: {
      call(o: any): any {
        return o;
      },
      apply(o: Object): Object {
        return o;
      },
    },
    toString: {
      call(o: unknown): string {
        return __objectTag(o);
      },
      apply(o: unknown): string {
        return __objectTag(o);
      },
    },
  };
}
