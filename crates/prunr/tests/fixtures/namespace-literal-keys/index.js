const math = require("./math");
if (typeof math === "object" && !math.disabled) {
  console.log(math["add"](1, 2), math[`mul`](2, 3));
}
