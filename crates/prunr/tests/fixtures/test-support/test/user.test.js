const { resetForTests } = require("../src/user");
const { make } = require("../src/user.in-memory");
const { help } = require("../src/helper");
resetForTests();
make();
help();
