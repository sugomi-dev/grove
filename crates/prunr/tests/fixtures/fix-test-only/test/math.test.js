const { add, mul } = require("../src/math");

test("math", () => expect(mul(add(1, 1), 2)).toBe(4));
