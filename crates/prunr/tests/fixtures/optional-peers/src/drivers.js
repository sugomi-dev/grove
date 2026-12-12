function open(driver) {
  switch (driver) {
    case "sqlite":
      return require("sqlite3");
    default:
      return import("redis");
  }
}
module.exports = { open };
