import { generateChallenges, loadDetector, parseNumbers } from "lmfpd-sdk";
import type { components } from "./api";
import raw from "../settings.toml?raw";
import { parse } from "smol-toml";
const limits = parse(raw);
let detector: Awaited<ReturnType<typeof loadDetector>> | undefined;
export function challenge() {
  const c = generateChallenges(1)[0];
  return { prompt: c.prompt, expected: c.expected_count };
}
export async function score(s: components["schemas"]["Sample"]) {
  if (new TextEncoder().encode(s.text).length > Number(limits.max_bytes))
    throw Error("E_SIZE");
  const numbers = parseNumbers(s.text).length;
  if (!numbers) throw Error("E_SAMPLE");
  detector ??= await loadDetector({ source: "bank", cache: "disabled" });
  const a = detector.analyze([{ text: s.text, expected_count: s.expected }]);
  return {
    ranked: a.results
      .slice(0, Number(limits.top))
      .map((x) => ({
        name: x.display_name,
        score: x.score,
        probability: x.probability,
      })),
    numbers,
    bank: detector.builtAt,
    insufficient: a.evidence.insufficient || a.decision !== "scored",
  };
}
