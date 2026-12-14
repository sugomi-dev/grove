const { pool } = require('./index');

exports.User = { all: () => pool.query('select * from users') };
exports.Order = { create: (order) => pool.query('insert into orders ...', [order]) };
