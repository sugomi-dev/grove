const express = require('express');
const config = require('./config');
const users = require('./routes/users');
const orders = require('./routes/orders');

const app = express();
app.use('/users', users);
app.use('/orders', orders);
app.listen(config.port);
