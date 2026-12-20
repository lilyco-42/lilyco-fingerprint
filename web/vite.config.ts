import { readFileSync } from "node:fs";
import { parse } from "smol-toml";
const { port } = parse(readFileSync("../settings.toml", "utf8"));
const proxy = {
  "/api": {
    target: "http://127.0.0.1:" + port,
    rewrite: (p: string) => p.slice(4),
  },
};
export default {
  server: { proxy },
  preview: { proxy },
  resolve: { dedupe: ["react", "react-dom"] },
};
