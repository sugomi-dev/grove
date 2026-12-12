let mask = (buffer) => buffer;
try {
  mask = require("bufferutil").mask;
} catch {}
module.exports = { mask };
