// Runs chibi-runtime's js/frontend.js on the layer 1 that examples/dump.rs recorded, as js/tts.mjs Speaker does, and
// checks that the Rust port gives the same sentences, ids, pitch marks and texts.
//   node tools/compare.mjs <dump.json>
import { readFileSync } from "node:fs";
import { finished, reader, sentences, shorter } from "../../chibi-runtime/js/frontend.js";

const dump = JSON.parse(readFileSync(process.argv[2], "utf8"));
const frontend = reader(dump.symbols);
const PITCH = ["", "L", "H", "F"];
let failures = 0;

function utterances(sentence, layers) {
  const key = sentence.normalize("NFKC").trim();
  const layer = layers[key];
  if (!layer) throw new Error(`no layer 1 recorded for ${JSON.stringify(key)}`);
  const result = layer.symbols.length ? frontend.fromLayer1(layer.symbols, layer.pitch, dump.pitch_values) : null;
  if (!result) return [];
  if (result.ids.length <= dump.max_tokens - 12) {
    return [{ sentence, ids: result.ids, stress: result.stress, text: result.symbols.map((s, i) => s + PITCH[result.stress[i]]).join(" ") }];
  }
  return shorter(sentence).flatMap((part) => utterances(part, layers));
}

for (const c of dump.cases) {
  const problems = [];
  if (finished(c.text) !== c.finished) problems.push(`finished: js ${JSON.stringify(finished(c.text))} rust ${JSON.stringify(c.finished)}`);
  const split = sentences(finished(c.text));
  if (JSON.stringify(split) !== JSON.stringify(c.sentences)) problems.push(`sentences: js ${JSON.stringify(split)} rust ${JSON.stringify(c.sentences)}`);
  const plan = split.flatMap((s) => utterances(s, c.layers));
  const rust = Array.isArray(c.plan) ? c.plan.map(({ sentence, ids, stress, text }) => ({ sentence, ids, stress, text })) : c.plan;
  if (JSON.stringify(plan) !== JSON.stringify(rust)) problems.push(`plan: js ${JSON.stringify(plan)}\n       rust ${JSON.stringify(rust)}`);
  const devoiced = plan.flatMap((u) => u.text.split(" ")).filter((s) => /^[IU]/.test(s)).length;
  console.log(`${problems.length ? "NG" : "OK"}  ${JSON.stringify(c.text).slice(0, 40)}  utterances ${plan.length}, devoiced ${devoiced}`);
  for (const p of problems) console.log("    " + p);
  failures += problems.length ? 1 : 0;
}
console.log(failures ? `${failures} case(s) differ` : `all ${dump.cases.length} cases agree`);
process.exit(failures ? 1 : 0);
