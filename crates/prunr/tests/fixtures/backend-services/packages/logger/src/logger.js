const pino = require("pino");

const transport = pino.transport({
  targets: [{ target: "./transport.js" }, { target: "pino-loki", options: {} }],
});
module.exports = pino({ transport: { target: "pino-pretty" } }, transport);
