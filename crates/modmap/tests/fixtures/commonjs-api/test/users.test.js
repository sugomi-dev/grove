const users = require('../src/routes/users');
const db = require('../src/db');

test('lists users', () => users, db);
