const { Pool } = require('pg');

const { DATABASE_URL, DB_POOL_SIZE = 10 } = process.env;

module.exports = new Pool({ connectionString: DATABASE_URL, max: Number(DB_POOL_SIZE) });
