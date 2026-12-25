// Runs chibi-runtime's js/frontend.js and the Speaker of js/tts.mjs on the layer 1 that examples/dump.rs recorded, and
// checks that the Rust port gives the same sentences, ids, pitch marks and texts.
//   node tools/compare.mjs <dump.json>
import { readFileSync } from "node:fs";
import { finished, sentences } from "../../chibi-runtime/js/frontend.js";
import { Speaker } from "../../chibi-runtime/js/tts.mjs";

const dump = JSON.parse(readFileSync(process.argv[2], "utf8"));
let failures = 0;
let layers;
const speaker = new Speaker(
  { voices: () => ["voice"], sample_rate: () => 24000, hop: () => 240, max_tokens: () => dump.max_tokens,
    pitch_values: () => dump.pitch_values, symbols: () => dump.symbols },
  { read_layer1(key) {
    if (!layers[key]) throw new Error(`no layer 1 recorded for ${JSON.stringify(key)}`);
    return layers[key];
  } });

for (const c of dump.cases) {
  const problems = [];
  if (finished(c.text) !== c.finished) problems.push(`finished: js ${JSON.stringify(finished(c.text))} rust ${JSON.stringify(c.finished)}`);
  const split = sentences(finished(c.text));
  if (JSON.stringify(split) !== JSON.stringify(c.sentences)) problems.push(`sentences: js ${JSON.stringify(split)} rust ${JSON.stringify(c.sentences)}`);
  layers = c.layers;
  const plan = split.flatMap((s) => speaker.utterances(s))
    .map(({ sentence, ids, stress, text }) => ({ sentence, ids: Array.from(ids), stress: Array.from(stress), text }));
  const rust = Array.isArray(c.plan) ? c.plan.map(({ sentence, ids, stress, text }) => ({ sentence, ids, stress, text })) : c.plan;
  if (JSON.stringify(plan) !== JSON.stringify(rust)) problems.push(`plan: js ${JSON.stringify(plan)}\n       rust ${JSON.stringify(rust)}`);
  const devoiced = plan.flatMap((u) => u.text.split(" ")).filter((s) => /^[IU]/.test(s)).length;
  console.log(`${problems.length ? "NG" : "OK"}  ${JSON.stringify(c.text).slice(0, 40)}  utterances ${plan.length}, devoiced ${devoiced}`);
  for (const p of problems) console.log("    " + p);
  failures += problems.length ? 1 : 0;
}
console.log(failures ? `${failures} case(s) differ` : `all ${dump.cases.length} cases agree`);
process.exit(failures ? 1 : 0);
