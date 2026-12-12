import { z } from 'zod';

const schema = z.object({
  PUBLIC_BASE_URL: z.url(),
  GITHUB_CLIENT_ID: z.string().min(1),
  PORT: z.coerce.number().default(3000),
});

export const env = schema.parse(process.env);
