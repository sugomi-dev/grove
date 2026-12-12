import { Text } from "react-native";
import { greet } from "../lib/greet";

export default function Home() {
  return <Text>{greet()}</Text>;
}
