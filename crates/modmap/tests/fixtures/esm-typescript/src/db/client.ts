import postgres from 'postgres';
import type { Row } from './types.js';
import { escape } from '../legacy/escape.cjs';

const sql = postgres();
export const query = (text: string): Promise<Row[]> => sql.unsafe(escape(text));
