import { MutStorage } from "../reject/typegpu";

@ValueType
export class Point {
  constructor(public word: u32) {}
}

export class Inputs {
  constructor(public out: MutStorage<u32>) {}
}

export function writeOther(res: Inputs): void {
  res.out[0] = new Point(1).word;
}
