// An enum used through another name gives the names of its numbers too.
enum E { X, Y } const e = E; console.log(e[0], e.X, e[E.Y]);
