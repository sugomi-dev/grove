const { User } = require('../db/models');

module.exports = async function users(req, res) {
  res.json(await User.all());
};
