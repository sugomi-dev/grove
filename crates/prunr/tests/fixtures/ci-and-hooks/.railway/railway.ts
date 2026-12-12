import { service } from 'railway/iac';

service('web', {
  build: { buildCommand: 'wait-on tcp:5432' },
  start: 'node src/web.js',
});
