// program: async-bounds
// purpose: print on both sides of an await before an array bounds trap
// exercises: T31
// questions: none

async function index(): Promise<i32> {
  return 0;
}

export async function main(): Promise<void> {
  print("before await");
  const offset: i32 = await index();
  print("after await");
  const values: i32[] = [];
  print(`${values[offset]}`);
}
