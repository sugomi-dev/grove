const { Pool } = require('pg');
const config = require('../config');

const pool = new Pool(config.database);

// The models register themselves on the pool they import back.
exports.pool = pool;
exports.models = require('./models');
