import { query } from './db/client.js';
import type { Config } from './config.js';

export const createApp = (config: Config) => query(`select ${config.port}`);
