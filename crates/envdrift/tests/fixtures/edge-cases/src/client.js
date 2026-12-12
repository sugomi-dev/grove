const proc = require('node:process');
const { env: e } = proc;
const settings = { ...e };
const copy = e;

module.exports = {
  settings,
  token: copy.API_TOKEN,
  region: 'REGION' in e ? e.REGION : 'us-east-1',
};
