import { defineNitroConfig } from "nitropack/config";

export default defineNitroConfig({ srcDir: "server", modules: ["nitro-cloudflare-dev"] });
