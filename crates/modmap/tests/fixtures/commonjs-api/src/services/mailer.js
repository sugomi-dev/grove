const config = require('../config');

exports.receipt = async (order) => {
  // A template only some orders need, loaded when one does.
  const { render } = await import('./templates.js');
  return render(order, config);
};
