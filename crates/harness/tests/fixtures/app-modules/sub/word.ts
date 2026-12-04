import { computePipeline, ComputePipelineSpec, MutStorage, simulateCompute } from "../typegpu";
import { word_HOST_RUNNABLE } from "./word.typegpu";

class WordLayout { constructor(public output: MutStorage<u32>) {} }
function writeWord(res: WordLayout): void { res.output[0] = 42; }
const word: ComputePipelineSpec = computePipeline(writeWord, {
  name: "word", workgroupSize: [1, 1, 1],
});

export function simulateWord(): u32 {
  const res = new WordLayout(new MutStorage<u32>([0]));
  simulateCompute(writeWord, res, word, [1, 1, 1], word_HOST_RUNNABLE);
  return res.output[0];
}
