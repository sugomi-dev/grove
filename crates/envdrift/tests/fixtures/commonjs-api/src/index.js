require('dotenv').config();
const express = require('express');
const db = require('./db');

const app = express();
const port = process.env.PORT || 3000;
if (process.env.NODE_ENV !== 'production') {
  app.use(require('morgan')('dev'));
}
app.get('/health', async (req, res) => res.json(await db.query('select 1')));
app.listen(port);
