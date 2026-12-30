// `Intl`'s constructors called as functions.
console.log(Intl.NumberFormat("en").format(1234.5));
console.log(Intl.DateTimeFormat("en", { timeZone: "UTC" }).format(0));
console.log(["b", "a"].sort(Intl.Collator("en").compare).join());
