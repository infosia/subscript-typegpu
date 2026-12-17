import { readFile } from "node:fs/promises";

export async function main(): Promise<void> {
  try {
    await readFile("tiny.txt");
  } catch (error) {
    if (error instanceof Error) {
      print(error.message);
    }
  }
}
