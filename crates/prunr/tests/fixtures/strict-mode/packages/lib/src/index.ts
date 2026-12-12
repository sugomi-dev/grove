import chalk from "chalk";
import { createRoot } from "react-dom/client";
import type { Simplify } from "type-fest";
import { z } from "zod";
import _ from "lodash";

export type Options = Simplify<{ color: string }>;

export const schema = z.object({ color: z.string() });

export function paint(options: Options): string {
  createRoot;
  return chalk.hex(options.color)(_.capitalize("hello"));
}
