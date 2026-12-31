export interface Box<T> { v: T }
export interface Base { id: number }
export function mk<T>(v: T): Box<T> { return { v }; }
