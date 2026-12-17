import { readFile } from "node:fs/promises";
import { ComputePipelineSpec, MutStorage, computePipeline } from "./typegpu";
import { probe_WGSL } from "./probe.typegpu";

class ProbeLayout {
  constructor(public words: MutStorage<u32>) {}
}

function writeWord(res: ProbeLayout): void {
  res.words[0] = 1;
}

const probe: ComputePipelineSpec = computePipeline(writeWord, {
  name: "probe",
  workgroupSize: [1, 1, 1],
});
const shader: string = probe_WGSL;
const pending: Promise<u8[]> = readFile("tiny.txt");

export async function main(): Promise<void> {
  try {
    const bytes: u8[] = await pending;
    print(`${bytes.length}`);
  } catch (error) {
    if (error instanceof Error) {
      print(error.message);
    }
  }
}
