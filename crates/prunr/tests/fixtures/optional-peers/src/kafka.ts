import type { Kafka } from "kafkajs";
export function topics(client: Kafka) {
  return client;
}
