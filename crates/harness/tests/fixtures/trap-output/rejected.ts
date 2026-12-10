// program: rejected
// purpose: reject a type mismatch before running main
// exercises: T31
// questions: none

export function main(): void {
  print("before");
  const value: i32 = "wrong type";
  print(`${value}`);
}
