import { computePipeline, ComputePipelineSpec, MutStorage } from "../reject/typegpu";

export class SharedLayout {
  constructor(public words: MutStorage<u32>) {}
}

export function writeWord(res: SharedLayout): void { res.words[0] = 1; }
const first: ComputePipelineSpec = computePipeline(writeWord, { name: "first", workgroupSize: [1, 1, 1] });
