process.env.DATABASE_URL = 'postgres://localhost:5432/test';
const db = require('../src/db');

test('connects', async () => {
  await db.query('select 1');
});
