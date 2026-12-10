// program: bounds
// purpose: print a line before an array bounds trap
// exercises: T31
// questions: none

export function main(): void {
  print("before");
  const values: i32[] = [];
  print(`${values[0]}`);
}
