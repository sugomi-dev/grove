import { createApp } from '@/app';
import type { Config } from './config.js';

const config: Config = { port: 3000 };
createApp(config);
if (process.argv.includes('--report')) await import('./report.js');
