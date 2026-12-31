/**
 * `Intl`: numbers, dates, lists, relative times and strings in the
 * languages of people, and `toLocaleString` / `localeCompare`, which use it.
 *
 * @remarks
 * The embedding program provides the languages (`Vm::set_intl`). Without
 * one, numbers and dates are always written as `en-US` does, strings compare
 * by UTF-16 code units, and `ListFormat` and `RelativeTimeFormat` throw.
 *
 * @example
 * ```ts
 * console.log(new Intl.NumberFormat("en-US").format(1234.5)); // "1,234.5"
 * ```
 *
 * @module
 */

import { call as __intl } from "native:intl";
import { hasField as __hasMember } from "reflect";

/** Whether the embedding program provides languages. */
function __hasIntl(): boolean {
  return __intl("", "", "") !== "";
}

/** What a formatter is made of, as its host reads it. */
function __intlSpec(locales: string | readonly string[] | undefined, options: unknown): string {
  const tags = locales === undefined ? undefined : typeof locales === "string" ? [locales] : locales;
  return JSON.stringify({ locales: tags, options: options });
}

/** `String(value)`, but `-0` with its sign. */
function __signed(value: number): string {
  return Object.is(value, -0) ? "-0" : String(value);
}

/** A number as text its host reads exactly. */
function __intlNumber(value: number | bigint | string): string {
  return typeof value === "string" ? "s" + value : typeof value === "bigint" ? "s" + value.toString() : "n" + __signed(value);
}

/** The time `date` stands for: now by default. */
function __intlTime(date: Date | number | undefined): number {
  const t = date === undefined ? Date.now() : typeof date === "number" ? date : date.getTime();
  if (isNaN(t) || Math.abs(t) > 8.64e15) {
    throw new RangeError("Invalid time value");
  }
  return Math.trunc(t);
}

/** `value` as `locales` write it with `options`. */
function __numberToLocale(
  value: number | bigint,
  locales: string | readonly string[] | undefined,
  options: Intl.NumberFormatOptions | undefined,
): string {
  return __hasIntl()
    ? __intl("NumberFormat.format", __intlSpec(locales, options), __intlNumber(value))
    : __enUsNumber(value, options);
}

/** Time `t` as `locales` write it with `options`; `which` as `__localeFormat`'s. */
function __dateToLocale(
  t: number,
  locales: string | readonly string[] | undefined,
  options: Intl.DateTimeFormatOptions | undefined,
  which: string,
): string {
  if (isNaN(t)) {
    return "Invalid Date";
  }
  return __hasIntl()
    ? __intl("DateTimeFormat.format:" + which, __intlSpec(locales, options), String(t))
    : __localeFormat(t, options, which);
}

/** How `a` sorts against `b` in `locales`. */
function __localeCompare(
  a: string,
  b: string,
  locales: string | readonly string[] | undefined,
  options: Intl.CollatorOptions | undefined,
): number {
  if (!__hasIntl()) {
    return a < b ? -1 : a > b ? 1 : 0;
  }
  return Number(__intl("Collator.compare", __intlSpec(locales, options), JSON.stringify([a, b])));
}

/** The tags of `locales` the host has data for. */
function __supportedLocales(locales: string | readonly string[]): string[] {
  return JSON.parse<string[]>(__intl("supportedLocalesOf", __intlSpec(locales, undefined), ""));
}

/** The locale and options a formatter of the host's uses, as JSON. */
function __intlResolved(kind: string, spec: string): string {
  if (!__hasIntl()) {
    throw new RangeError("Intl." + kind + ": the embedding program provides no languages");
  }
  return __intl(kind + ".resolvedOptions", spec, "");
}

/** `spec` with the locale it resolved to: later changes of the default do not reach it. */
function __intlFixed(resolved: string, options: unknown): string {
  return __intlSpec(JSON.parse<{ locale: string }>(resolved).locale, options);
}

/**
 * The number as people write it in `locales` (see {@link Intl}): `1,234.5`.
 */
Number.prototype.toLocaleString = function (
  this: number,
  locales?: string | readonly string[],
  options?: Intl.NumberFormatOptions,
): string {
  return __numberToLocale(this, locales, options);
};

/** The integer as people write it in `locales` (see {@link Intl}): `1,234`. */
__bigint.prototype.toLocaleString = function (
  this: bigint,
  locales?: string | readonly string[],
  options?: Intl.NumberFormatOptions,
): string {
  return __numberToLocale(this, locales, options);
};

/** What the elements' `toLocaleString` give, joined by commas. */
Array.prototype.toLocaleString = function <T>(
  this: readonly T[],
  locales?: string | readonly string[],
  options?: Intl.NumberFormatOptions & Intl.DateTimeFormatOptions,
): string {
  let out = "";
  for (let i: i32 = 0; i < this.length; i++) {
    if (i > 0) {
      out += ",";
    }
    // (Each is given the arguments, whatever its method takes.)
    const x: any = this[i];
    if (x !== null && x !== undefined) {
      out += x.toLocaleString(locales, options);
    }
  }
  return out;
};

/** Of a value whose type does not have the method: its own, else its text. */
Object.prototype.toLocaleString = function (
  this: unknown,
  locales?: string | readonly string[],
  options?: any,
): string {
  const value: any = this;
  if (typeof value === "number" || typeof value === "bigint") {
    return __numberToLocale(value, locales, options);
  }
  const own = Array.isArray(value) || (typeof value === "object" && __hasMember(value, "toLocaleString"));
  return own ? value.toLocaleString(locales, options) : String(value);
};
Boolean.prototype.toLocaleString = function (this: boolean): string {
  return String(this);
};

/** The digits of `value`, at least 0, as `String` gives them, without an exponent. */
function __plainDecimal(value: number | bigint): string {
  const text = `${value}`;
  const e = text.indexOf("e");
  if (e < 0) return text;
  const exponent = Number(text.slice(e + 1));
  const digits = text.slice(0, e).replace(".", "");
  return exponent < 0 ? "0." + "0".repeat(-exponent - 1) + digits : digits.padEnd(exponent + 1, "0");
}

/** The decimal number `text` with at most `places` digits after its point, a half rounded up. */
function __roundedDecimal(text: string, places: number): string {
  const dot = text.indexOf(".");
  if (dot < 0 || text.length - dot - 1 <= places) return text;
  const digits = (text.slice(0, dot) + text.slice(dot + 1, dot + 1 + places)).split("");
  let i = digits.length - 1;
  if (text.charAt(dot + 1 + places) >= "5") {
    while (i >= 0 && digits[i] === "9") digits[i--] = "0";
    if (i < 0) digits.unshift("1");
    else digits[i] = String(Number(digits[i]) + 1);
  }
  const point = digits.length - places;
  return digits.slice(0, point).join("") + (places > 0 ? "." + digits.slice(point).join("") : "");
}

/**
 * `value` as `en-US` writes it: digits grouped by thousands with `,`, at most
 * `maximumFractionDigits` (3) and at least `minimumFractionDigits` (0)
 * digits after the point.
 */
function __enUsNumber(
  value: number | bigint,
  options: Intl.NumberFormatOptions | undefined,
): string {
  if (typeof value === "number") {
    if (value !== value) {
      return "NaN";
    }
    if (value === Infinity || value === -Infinity) {
      return value < 0 ? "-∞" : "∞";
    }
  }
  const min = options?.minimumFractionDigits ?? 0;
  const max = Math.max(options?.maximumFractionDigits ?? Math.max(3, min), min);
  const text = __roundedDecimal(__plainDecimal(value < 0 ? -value : value), max);
  const dot = text.indexOf(".");
  let int = dot < 0 ? text : text.slice(0, dot);
  let frac = dot < 0 ? "" : text.slice(dot + 1);
  frac = frac.padEnd(min, "0");
  while (frac.length > min && frac.endsWith("0")) {
    frac = frac.slice(0, frac.length - 1);
  }
  let grouped = "";
  while (int.length > 3) {
    grouped = "," + int.slice(int.length - 3) + grouped;
    int = int.slice(0, int.length - 3);
  }
  grouped = int + grouped;
  const sign = value < 0 || Object.is(value, -0) ? "-" : "";
  return sign + grouped + (frac.length > 0 ? "." + frac : "");
}

/**
 * Negative, zero or positive as the string sorts before, with or after
 * `that` in `locales` (see {@link Intl}).
 */
String.prototype.localeCompare = function (
  this: string,
  that: string,
  locales?: string | readonly string[],
  options?: Intl.CollatorOptions,
): number {
  return __localeCompare(this, that, locales, options);
};

namespace Intl {
  export type LocalesArgument = string | readonly string[] | undefined;

  export interface NumberFormatOptions {
    localeMatcher?: "lookup" | "best fit";
    style?: "decimal" | "percent" | "currency" | "unit";
    currency?: string;
    currencyDisplay?: "code" | "symbol" | "name" | "narrowSymbol";
    currencySign?: "standard" | "accounting";
    unit?: string;
    unitDisplay?: "short" | "long" | "narrow";
    notation?: "standard" | "scientific" | "engineering" | "compact";
    compactDisplay?: "short" | "long";
    signDisplay?: "auto" | "never" | "always" | "exceptZero" | "negative";
    useGrouping?: boolean | "min2" | "auto" | "always" | "true" | "false";
    minimumIntegerDigits?: number;
    minimumFractionDigits?: number;
    maximumFractionDigits?: number;
    minimumSignificantDigits?: number;
    maximumSignificantDigits?: number;
    roundingPriority?: "auto" | "morePrecision" | "lessPrecision";
    roundingIncrement?: number;
    roundingMode?: "ceil" | "floor" | "expand" | "trunc" | "halfCeil" | "halfFloor" | "halfExpand" | "halfTrunc" | "halfEven";
    trailingZeroDisplay?: "auto" | "stripIfInteger";
    numberingSystem?: string;
  }
  export interface ResolvedNumberFormatOptions {
    locale: string;
    numberingSystem: string;
    style: "decimal" | "percent" | "currency" | "unit";
    currency?: string;
    currencyDisplay?: "code" | "symbol" | "name" | "narrowSymbol";
    currencySign?: "standard" | "accounting";
    unit?: string;
    unitDisplay?: "short" | "long" | "narrow";
    minimumIntegerDigits: number;
    minimumFractionDigits?: number;
    maximumFractionDigits?: number;
    minimumSignificantDigits?: number;
    maximumSignificantDigits?: number;
    useGrouping: "min2" | "auto" | "always" | false;
    notation: "standard" | "scientific" | "engineering" | "compact";
    compactDisplay?: "short" | "long";
    signDisplay: "auto" | "never" | "always" | "exceptZero" | "negative";
    roundingIncrement: number;
    roundingMode: string;
    roundingPriority: "auto" | "morePrecision" | "lessPrecision";
    trailingZeroDisplay: "auto" | "stripIfInteger";
  }
  export interface NumberFormatPart {
    type: string;
    value: string;
  }
  /** Writes numbers as a language does. */
  export class NumberFormat {
    private readonly options: NumberFormatOptions | undefined;
    private readonly spec: string = "";
    private readonly resolved: string = "";
    /**
     * @param locales - The languages asked for, best first (the program's by
     *   default).
     * @param options - How numbers are written.
     */
    constructor(locales?: string | readonly string[], options?: NumberFormatOptions) {
      this.options = options;
      if (__hasIntl()) {
        this.resolved = __intlResolved("NumberFormat", __intlSpec(locales, options));
        this.spec = __intlFixed(this.resolved, options);
      }
    }
    /** The number as text. */
    format(value: number | bigint | string): string {
      return this.spec === ""
        ? __enUsNumber(typeof value === "string" ? Number(value) : value, this.options)
        : __intl("NumberFormat.format", this.spec, __intlNumber(value));
    }
    /** The number's text in its parts. */
    formatToParts(value?: number | bigint | string): NumberFormatPart[] {
      const number = value === undefined ? NaN : value;
      return this.spec === ""
        ? [{ type: "literal", value: this.format(number) }]
        : JSON.parse<NumberFormatPart[]>(__intl("NumberFormat.formatToParts", this.spec, __intlNumber(number)));
    }
    /** The language and options used. */
    resolvedOptions(): ResolvedNumberFormatOptions {
      if (this.spec !== "") {
        return JSON.parse<ResolvedNumberFormatOptions>(this.resolved);
      }
      const min = this.options?.minimumFractionDigits ?? 0;
      return {
        locale: "en-US",
        numberingSystem: "latn",
        style: "decimal",
        minimumIntegerDigits: 1,
        minimumFractionDigits: min,
        maximumFractionDigits: Math.max(this.options?.maximumFractionDigits ?? Math.max(3, min), min),
        useGrouping: "auto",
        notation: "standard",
        signDisplay: "auto",
        roundingIncrement: 1,
        roundingMode: "halfExpand",
        roundingPriority: "auto",
        trailingZeroDisplay: "auto",
      };
    }
    /** The tags of `locales` whose language numbers are written in. */
    static supportedLocalesOf(locales: string | readonly string[]): string[] {
      return __supportedLocales(locales);
    }
  }

  export interface DateTimeFormatOptions {
    localeMatcher?: "lookup" | "best fit";
    calendar?: string;
    numberingSystem?: string;
    weekday?: "long" | "short" | "narrow";
    era?: "long" | "short" | "narrow";
    year?: "numeric" | "2-digit";
    month?: "numeric" | "2-digit" | "long" | "short" | "narrow";
    day?: "numeric" | "2-digit";
    dayPeriod?: "narrow" | "short" | "long";
    hour?: "numeric" | "2-digit";
    minute?: "numeric" | "2-digit";
    second?: "numeric" | "2-digit";
    fractionalSecondDigits?: 1 | 2 | 3;
    timeZoneName?: "short" | "long" | "shortOffset" | "longOffset" | "shortGeneric" | "longGeneric";
    formatMatcher?: "basic" | "best fit";
    hour12?: boolean;
    hourCycle?: "h11" | "h12" | "h23" | "h24";
    timeZone?: string;
    dateStyle?: "full" | "long" | "medium" | "short";
    timeStyle?: "full" | "long" | "medium" | "short";
  }
  /** The locale and settings a `DateTimeFormat` uses. */
  export interface ResolvedDateTimeFormatOptions {
    locale: string;
    calendar: string;
    numberingSystem: string;
    timeZone: string;
    hourCycle?: "h11" | "h12" | "h23" | "h24";
    hour12?: boolean;
    weekday?: string;
    era?: string;
    year?: string;
    month?: string;
    day?: string;
    hour?: string;
    minute?: string;
    second?: string;
    fractionalSecondDigits?: number;
    timeZoneName?: string;
    dateStyle?: string;
    timeStyle?: string;
  }
  export interface DateTimeFormatPart {
    type: string;
    value: string;
  }
  /** Writes dates and times as a language does. */
  export class DateTimeFormat {
    private readonly options: DateTimeFormatOptions | undefined;
    private readonly spec: string = "";
    private readonly resolved: string = "";
    /**
     * @param locales - The languages asked for, best first (the program's by
     *   default).
     * @param options - The parts written and how.
     */
    constructor(locales?: string | readonly string[], options?: DateTimeFormatOptions) {
      this.options = options;
      if (__hasIntl()) {
        this.resolved = __intlResolved("DateTimeFormat", __intlSpec(locales, options));
        this.spec = __intlFixed(this.resolved, options);
      }
    }
    /**
     * Formats `date` (now by default): its date part unless the options
     * name other parts. Throws `RangeError` for an invalid date.
     */
    format(date?: Date | number): string {
      const t = __intlTime(date);
      return this.spec === "" ? __localeFormat(t, this.options, "date") : __intl("DateTimeFormat.format:any-date", this.spec, String(t));
    }
    /** The date's text in its parts. */
    formatToParts(date?: Date | number): DateTimeFormatPart[] {
      return this.spec === ""
        ? [{ type: "literal", value: this.format(date) }]
        : JSON.parse<DateTimeFormatPart[]>(__intl("DateTimeFormat.formatToParts", this.spec, String(__intlTime(date))));
    }
    /** The locale and settings used. */
    resolvedOptions(): ResolvedDateTimeFormatOptions {
      return this.spec === ""
        ? { locale: "en-US", calendar: "gregory", numberingSystem: "latn", timeZone: "UTC" }
        : JSON.parse<ResolvedDateTimeFormatOptions>(this.resolved);
    }
    /** The tags of `locales` whose language dates are written in. */
    static supportedLocalesOf(locales: string | readonly string[]): string[] {
      return __supportedLocales(locales);
    }
  }

  export interface ListFormatOptions {
    localeMatcher?: "lookup" | "best fit";
    type?: "conjunction" | "disjunction" | "unit";
    style?: "long" | "short" | "narrow";
  }
  export interface ResolvedListFormatOptions {
    locale: string;
    type: "conjunction" | "disjunction" | "unit";
    style: "long" | "short" | "narrow";
  }
  export interface ListFormatPart {
    type: "element" | "literal";
    value: string;
  }
  /** Joins lists as a language does ("a, b, and c"). */
  export class ListFormat {
    private readonly spec: string;
    private readonly resolved: string;
    constructor(locales?: string | readonly string[], options?: ListFormatOptions) {
      this.resolved = __intlResolved("ListFormat", __intlSpec(locales, options));
      this.spec = __intlFixed(this.resolved, options);
    }
    /** The items as one text. */
    format(list: Iterable<string>): string {
      return __intl("ListFormat.format", this.spec, JSON.stringify([...list]));
    }
    /** The text in its parts. */
    formatToParts(list: Iterable<string>): ListFormatPart[] {
      return JSON.parse<ListFormatPart[]>(__intl("ListFormat.formatToParts", this.spec, JSON.stringify([...list])));
    }
    /** The language and options used. */
    resolvedOptions(): ResolvedListFormatOptions {
      return JSON.parse<ResolvedListFormatOptions>(this.resolved);
    }
    /** The tags of `locales` whose language lists are written in. */
    static supportedLocalesOf(locales: string | readonly string[]): string[] {
      return __supportedLocales(locales);
    }
  }

  export type RelativeTimeFormatUnit =
    | "year" | "years" | "quarter" | "quarters" | "month" | "months" | "week" | "weeks"
    | "day" | "days" | "hour" | "hours" | "minute" | "minutes" | "second" | "seconds";
  export interface RelativeTimeFormatOptions {
    localeMatcher?: "lookup" | "best fit";
    numeric?: "always" | "auto";
    style?: "long" | "short" | "narrow";
  }
  export interface ResolvedRelativeTimeFormatOptions {
    locale: string;
    style: "long" | "short" | "narrow";
    numeric: "always" | "auto";
    numberingSystem: string;
  }
  export interface RelativeTimeFormatPart {
    type: string;
    value: string;
    unit?: string;
  }
  /** Writes counts of a unit as times before or after now ("in 2 days"). */
  export class RelativeTimeFormat {
    private readonly spec: string;
    private readonly resolved: string;
    constructor(locales?: string | readonly string[], options?: RelativeTimeFormatOptions) {
      this.resolved = __intlResolved("RelativeTimeFormat", __intlSpec(locales, options));
      this.spec = __intlFixed(this.resolved, options);
    }
    /** `value` units from now as text. */
    format(value: number, unit: RelativeTimeFormatUnit): string {
      return __intl("RelativeTimeFormat.format:" + unit, this.spec, __signed(value));
    }
    /** The text in its parts. */
    formatToParts(value: number, unit: RelativeTimeFormatUnit): RelativeTimeFormatPart[] {
      return JSON.parse<RelativeTimeFormatPart[]>(
        __intl("RelativeTimeFormat.formatToParts:" + unit, this.spec, __signed(value)),
      );
    }
    /** The language and options used. */
    resolvedOptions(): ResolvedRelativeTimeFormatOptions {
      return JSON.parse<ResolvedRelativeTimeFormatOptions>(this.resolved);
    }
    /** The tags of `locales` whose language times are written in. */
    static supportedLocalesOf(locales: string | readonly string[]): string[] {
      return __supportedLocales(locales);
    }
  }

  export interface CollatorOptions {
    usage?: "sort" | "search";
    localeMatcher?: "lookup" | "best fit";
    numeric?: boolean;
    caseFirst?: "upper" | "lower" | "false";
    sensitivity?: "base" | "accent" | "case" | "variant";
    collation?: string;
    ignorePunctuation?: boolean;
  }
  export interface ResolvedCollatorOptions {
    locale: string;
    usage: string;
    sensitivity: string;
    ignorePunctuation: boolean;
    collation: string;
    caseFirst: string;
    numeric: boolean;
  }
  /** Compares strings as a language sorts them. */
  export class Collator {
    private readonly spec: string = "";
    private readonly resolved: string = "";
    constructor(locales?: string | readonly string[], options?: CollatorOptions) {
      if (__hasIntl()) {
        const spec = __intlSpec(locales, options);
        this.resolved = __intlResolved("Collator", spec);
        // (With the tags as written: their keywords are options too.)
        this.spec = locales === undefined ? __intlFixed(this.resolved, options) : spec;
      }
    }
    /** Negative when `a` sorts before `b`, positive when after, else 0. */
    compare(a: string, b: string): number {
      if (this.spec === "") {
        return a < b ? -1 : a > b ? 1 : 0;
      }
      return Number(__intl("Collator.compare", this.spec, JSON.stringify([a, b])));
    }
    /** The language and options used. */
    resolvedOptions(): ResolvedCollatorOptions {
      return this.spec === ""
        ? {
            locale: "en-US",
            usage: "sort",
            sensitivity: "variant",
            ignorePunctuation: false,
            collation: "default",
            caseFirst: "false",
            numeric: false,
          }
        : JSON.parse<ResolvedCollatorOptions>(this.resolved);
    }
    /** The tags of `locales` whose language strings are sorted in. */
    static supportedLocalesOf(locales: string | readonly string[]): string[] {
      return __supportedLocales(locales);
    }
  }

  /** `locales` in their canonical form, each once. */
  export function getCanonicalLocales(locales?: string | readonly string[]): string[] {
    return JSON.parse<string[]>(__intl("getCanonicalLocales", __intlSpec(locales, undefined), ""));
  }
  /** The values of `key` the program knows (`"timeZone"`: its named zones). */
  export function supportedValuesOf(key: "calendar" | "collation" | "currency" | "numberingSystem" | "timeZone" | "unit"): string[] {
    return JSON.parse<string[]>(__intl("supportedValuesOf", key, ""));
  }
}
