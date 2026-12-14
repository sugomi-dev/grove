import { query } from './db/client.js';

export default query('select count(*) from orders');
