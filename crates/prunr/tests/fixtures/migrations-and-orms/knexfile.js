module.exports = {
  development: { client: "pg", migrations: { directory: "./db/migrations" } },
  production: {
    client: "pg",
    connection: process.env.DATABASE_URL,
    migrations: { directory: "./db/migrations" },
  },
};
