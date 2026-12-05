import { Uniform } from "../typegpu";

export function main(): void {
  print(`bare=${new Uniform<u32>(7).$}`);
}
