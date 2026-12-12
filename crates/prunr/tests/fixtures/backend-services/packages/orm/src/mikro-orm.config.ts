import { defineConfig } from "@mikro-orm/postgresql";

export default defineConfig({
  entities: ["./dist/entities"],
  entitiesTs: ["./src/entities"],
  migrations: { path: "./dist/migrations", pathTs: "./src/migrations" },
});
