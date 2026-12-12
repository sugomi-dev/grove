import { DataSource } from "typeorm";

export const AppDataSource = new DataSource({
  type: "postgres",
  migrations: [__dirname + "/migration/*.ts"],
});
