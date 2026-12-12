import { env } from 'node:process';
import http from 'node:http';

http.createServer((req, res) => res.end('ok')).listen(Number(env.API_PORT ?? 3000));
