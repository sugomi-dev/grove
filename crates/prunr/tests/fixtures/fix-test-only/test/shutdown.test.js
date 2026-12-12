// A graceful shutdown nobody wired up.
const shutdown = require("../src/shutdown");

test("shutdown", () => shutdown());
