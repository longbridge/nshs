// Typed declarations of nsh's renderer functions (`nsh:rt`) that the
// compiled JSX calls: a draft, for checking compiled code with ts-lite.
import type { JSX, ViewRef } from "nsh/types";

type Element = JSX.Element;

export declare function element(tag: string): ViewRef;
export declare function text(value: string): ViewRef;
export declare function append(parent: ViewRef, child: ViewRef): void;
export declare function insert(parent: ViewRef, value: Element, marker?: ViewRef): void;
export declare function prop(node: ViewRef, name: string, value: unknown): void;
/** `made`: `value` makes an object of its own each time. */
export declare function bindProp(node: ViewRef, name: string, value: () => unknown, made?: boolean): void;
export declare function spread(node: ViewRef, source: unknown, skip?: Record<string, number>): void;
export declare function component<R>(render: () => R): R;
export declare function bare<R>(c: (props: {}) => R): R;
export declare function cond(when: () => unknown, then: () => Element, otherwise?: () => Element): Element;
export declare function each<T>(
  of: () => readonly T[],
  render: (item: T, index: () => number) => Element,
  key?: (item: T) => unknown,
): Element;
/** Calls component `c` with the props of `parts` merged (later ones win;
 * a function part is a spread whose value changes). */
export declare function merge<P extends object, R>(c: (props: P) => R, ...parts: (Partial<P> | (() => unknown))[]): R;
export declare function ref(target: unknown, node: unknown, name?: string): boolean;
export { List as list } from "nsh";
export declare function template(desc: unknown): unknown;
/** Makes what `template` describes. The first `count` of its nodes (all,
 * without) live as long as the root; the others are [`part`]s. */
export declare function clone(template: unknown, count?: number): ViewRef;
/** Node `node` of what `clone` made as `root`, in `parent`: a `tag`. It has
 * the `count` nodes from it on live as long as it does. */
export declare function part(root: ViewRef, node: number, count: number, parent: ViewRef, tag: string): ViewRef;
