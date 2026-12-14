const { Order } = require('../db/models');
const mailer = require('../services/mailer');

module.exports = async function orders(req, res) {
  const order = await Order.create(req.body);
  await mailer.receipt(order);
  res.json(order);
};
