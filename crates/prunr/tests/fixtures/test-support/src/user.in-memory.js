const { matches } = require("./matches");
const { normalize } = require("./normalize");
const { share } = require("./shared");
module.exports = { make() { return matches() && normalize() && share(); }, stale() {} };
