# language-request — nine language items escalated as R39

2026-09-02. Escalated to the subscript owner as R39, written to
subscript's `HANDOFF.md` (https://github.com/infosia/subscript).
Every diagnostic was measured with `subscript check` and
`subscript run` built from the workspace pin `e1c2be1`.

| Item | Ask | Status at escalation |
|---|---|---|
| R39.1 | `Ref<T>` opt-in reference parameter for a `@CStruct` value | requested. The `struct` keyword form is withdrawn: `tsc` rejects it |
| R39.2 | operators on value classes | withdrawn: `tsc` rejects `a + b` on class operands (TS2365) |
| R39.3 | `x.name op= v`, `a[i] op= v`, `++`, `--` as checker sugar | requested |
| R39.4 | stable S-codes for unknown name, duplicate declaration, unknown member | requested |
| R39.5 | `??` and `?.` over `Ref \| null` | requested |
| R39.6 | method type parameters, on instance and static methods | requested |
| R39.7 | `tools/downstream.sh` in subscript, a downstream gate run before a re-pin | requested |
| R39.8 | static members: a static read accessor with no write accessor | requested, low weight. §71 statics are implemented at `e1c2be1`. Statics on generic classes and in `declare class` are not requested |
| R39.9 | overloads by parameter type, one body monomorphized per signature, the union legal only in the implementation signature | requested. Overloads by arity are recorded, not requested: the `undefined` guard crosses S012 |

## Evidence from this tree

- R39.1: a write through a value parameter that the function reads
  back compiles with no diagnostic and does not reach the caller.
  W004 covers the write-only case only. The P16 drag defect had this
  shape (`specs/tracking/p16-texture-arrays.md`, fix `01fa15e`).
- R39.2: 260 `.add(`, 77 `.scale(`, 38 `.sub(`, 21 `.dot(` sites in
  `programs/`, `examples/`, and `lib/`.
- R39.3: six hand-spelled rewrites, one on an accessor and five on
  fields or indices.
- R39.4: `S100` is cited twelve times in `specs/tracking/` for four
  different rules.
- R39.5: 279 `=== null` comparisons. 103 of them print a failure and
  return, and neither operator shortens that shape.
- R39.6: 58 `createBuffer<T>(` calls and 172 `Context.*<T>` calls,
  every one a free function or a `Context` static.
- R39.7: the candidate pin `c45d164` stopped every program
  (`specs/tracking/lowering-request.md`). The path-patch recipe
  resolves with `cargo metadata --offline`.
- R39.8: a static method and a `static readonly` field on a
  `@CStruct` value class run at `e1c2be1`. Two `policy.toml` reasons
  are false since §71: "static fields and user-defined namespaces are
  unavailable" (five namespace singletons, 469 constant reads) and
  "static methods are unavailable" (the `GPUDevice` constructor
  shape). The 30 free vector and matrix factories (92 call sites)
  can become static methods after the kernel generator emits a
  static call. This is downstream work, open.
- R39.9: the overload probe (method `mul(f32)` and `mul(V2)`, free
  `abs(f32)` and `abs(i32)`, an `instanceof` branch in the body)
  passes `tsc --strict` under subscript's `prelude/` with exit 0.
  `subscript check` rejects it at the duplicate name. `scale` and
  `mul` unify into one name at 80 call sites. The 27 vector factories
  wait on arity overloads and do not move.

## Downstream acceptance

R39.3, R39.5, R39.6, R39.8, and R39.9 land here as a sweep with every
`.wgsl` and `.expected` golden byte-identical, as R37 did. R39.1 has
no sweep today. R39.4 changes citations in `specs/tracking/` only.

## Downstream work opened by §71, not by R39

The two false `policy.toml` reasons and the factory sweep are a phase
on this side, the same shape as P14 after R37. Not started.

## R39 landed (2026-09-02), re-pin (2026-09-03)

subscript decided the nine items at `25c9437` (contract §82) and
landed six of them by `d45c0c1`. The record is subscript's
`specs/tracking/r39-six-requests.md` and
`specs/tracking/r39-overloads-deferred.md`.

| Item | Decision |
|---|---|
| R39.1 `Ref<T>` | deferred (owner). Zero downstream sites |
| R39.2 operators | withdrawn |
| R39.3 compound assignment sugar | landed, §82.1 |
| R39.4 three codes | landed, §82.2: S016 unknown name, S017 duplicate declaration, S018 unknown member |
| R39.5 `??`, `?.` | landed narrowed, §82.3. `?.` is legal as the whole left operand of `??` and as a call statement only, because `tsc` types a chain as `T \| undefined` |
| R39.6 method type parameters | landed, §82.4, instance and static. Type arguments are explicit |
| R39.7 downstream tool | landed, subscript `tools/downstream.sh` |
| R39.8 static read accessor | landed, §82.5 |
| R39.9 overloads | deferred (owner). The request's resolution rule 4 fails for two numeric signatures: `i32` and `f32` are one `number` to `tsc`. The narrowed shape (signatures differ by a kind `tsc` cannot assign across) is recorded there |

### The re-pin

The workspace moved from `e1c2be1` to `d45c0c1`. Two fixtures moved
their expected code, and each move was measured against the
`d45c0c1` CLI before the gate ran:

| Fixture | From | To | Measured message |
|---|---|---|---|
| `k28-half-builtin` | S100 | S018 | `` `Vec3h` has no method `abs` `` |
| `pi4-invocation-field` | S100 | S018 | `` `Ctx` has no member `unknown` `` |

A correction. The four `sc3-*` fixtures import a constant that the
rejected schema never emits, and the missing-export diagnostic is
S016 at `d45c0c1`. They were moved to S016 and the gate went red: the
first diagnostic of each fixture is the value-class field whitelist
message, which stays S100, and the harness matches the first
diagnostic. The four fixtures stay at S100.

Every `.wgsl` and `.expected` golden is byte-identical across the
re-pin. subscript's downstream run stopped at `k28`, the first
mismatch, so `pi4` was found here.

Evidence at `d45c0c1`: `tools/gate.sh` green, 265 passed, 1 ignored,
146.5 s wall. `tools/gate.sh --require-backend` with yawgpu Noop
green, 265 passed, 1 ignored, 215.7 s wall.

### Downstream work opened by R39, not started

- One `x.$ = x.$ + v` site can become `x.$ += v` (R39.3).
- The `S100` citations in this directory for "unknown type name",
  "duplicate declaration", and "has no method" name S016, S017, and
  S018 at `d45c0c1`. They stay as written, because each names the pin
  it was measured at.
- The two false `policy.toml` reasons and the factory sweep (§71,
  recorded above).
- A `Root`-shaped class with `create<T>` is now possible (R39.6). It
  is a design decision for `specs/blocks/library.md` first.

### Two more re-pins (2026-09-03)

The workspace moved from `d45c0c1` to `db3449d`, then to `587d6da`.
Both re-pins carry subscript changes that this project did not ask
for. No fixture and no golden moved. `specs/tracking/windows.md`
records the gate evidence at `ada9e24`.

## R40 — §108 and the layout class (2026-09-12)

The workspace pin moves from `ed7a668` to `403f8fc`. subscript §108
(`specs/blocks/compiler.md` at `403f8fc`) requires every class field
to hold a value before the constructor returns: an initializer, or a
top-level constructor assignment. A `!` assertion does not count.
Ambient declarations and `@Descriptor` members are exempt.

Measured at `403f8fc` before any change: `subscript-typegpu-gen`
9 passed, 59 failed, 2.91 s. `subscript-typegpu-harness` 20 passed,
24 failed, 8.05 s. The harness stops at the first diagnostic of
`lib/typegpu.ts` (`VertexInvocation.vertexIndex!`). With the three
`!` fields of the builtin carriers given initializers, the next
diagnostics were `UiRenderLayout`, `SaxpyLayout`, and the ten schema
classes of `programs/b01-layout.ts`: 28 passed, 16 failed, 15.14 s.

Two shapes fail. **A**: the PI3 layout class, `name!: Wrapper<T>`
fields and no constructor. 33 program classes, 4 library classes,
54 example classes, and the two builtin carriers. Stock `tsc`
accepts the shape. **B**: a `@CStruct` schema with bare fields and no
constructor. The ten classes of `programs/b01-layout.ts` and the
schema fixtures inside the generator tests. Stock `tsc` answers
TS2564, so subscript's invariant 5 forbids a language-side exemption
for B. The 93 schema classes with an assigning constructor, and the
72 `!` members inside `@Descriptor` classes, pass.

The request to subscript (2026-09-12) asked for A1: a construction-site
form of rule 2, where `const x = new C()` followed by a top-level
assignment of every `!` field counts as assigned. It named A2 (exempt a
class whose every field carries `!`) as weaker, and A3 (a layout class
becomes a `@Descriptor`) as the downstream-only alternative.

**Reply (2026-09-12): A1 and A2 declined. No subscript change.** The
language has one form for members the use site supplies, the
`@Descriptor` literal with R17 `!` members, and A1 adds a second
spelling that is legal at one syntactic position only. The barrier is
PI3, which says "never instantiated by the author" while the CPU lane
instantiates the class in 24 programs. The reply recommends A4: a
constructor that assigns every field from its parameters, the spelling
the S100 diagnostic names. Probed by the subscript side at `403f8fc`:
the A4 form is `tsc`-clean, passes `subscript check`, and runs on the
dev tier. The reply carries no subscript commit. Cite
`specs/blocks/compiler.md` §108.1 rule 1 at `403f8fc`.

**Decision (owner, 2026-09-12): A4.** `specs/blocks/pipeline.md` PI3
Rev 1: a layout class declares one constructor that takes one
parameter per field in declaration order and assigns each. The
generator reads the field list and never reads the constructor. Shape
B takes initializers or constructors in the program and the fixtures.

### The round (2026-09-12)

The generator's `layout()` accepts one constructor of the PI3 Rev 1
form and reports the first departure of seven kinds: no constructor,
no parameter for a field, a parameter type that differs, a missing
assignment, a statement that is not `this.<field> = <parameter>` in
order, an extra parameter, an extra statement. Three reject fixtures
demonstrate the red: `pi3-constructor-order`, `pi3-constructor-extra`,
`pi3-constructor-missing`, each with one diagnostic that names the
departure. `pi3-non-field` keeps its method and stays red.

Changed: 34 program layout classes, 54 example layout classes, 4
library layout classes, the two builtin carriers, 31 CPU-lane
construction sites, the ten schema classes of `b01-layout` (six by
initializer, four by constructor), 78 fixture classes, 59 inline test
classes, 7 document quotes. Measured: a `@CStruct` schema class accepts
a field initializer, and a `FixedArray<T, N>` constructor parameter is
legal at `403f8fc`.

Every `.expected` and `.wgsl` golden is byte-identical across the
re-pin.

Evidence at `403f8fc`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
224.15 s wall. The gate needs `SUBSCRIPT_TYPEGPU_BACKEND_LIB` as an
absolute path: the harness tests run with `crates/harness` as the
working directory, and a relative path fails every backend test at
`dlopen`.

### Re-pin to `b8b9739` (2026-09-12)

The workspace pin moves from `403f8fc` to `b8b9739`. The five subscript
commits between them split `cemit.rs`, `lower/func.rs`, `lir.rs`, and
`check/expr.rs` into child modules under 2,000 lines and split the
compiler contract into one file per section. No language rule changed.
No fixture and no golden moved.

Evidence at `b8b9739`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
245.8 s wall. The wall time includes a cold compile of the four
subscript crates.

### Re-pin to `082657b` (2026-09-20)

The workspace pin moves from `b8b9739` to `082657b`. The subscript
range holds 125 commits. It adds the sandbox compile profile (§109),
one reservation for each dev-JIT module (§110), a callback
registration with an explicit end (§111), and the reserved position
id 0 (§112). `082657b` is the last commit in the range that changes a
crate. The `swc_ecma_parser` fork moves from `c603b41` to `affcb6e`,
the revision in subscript's `Cargo.lock`.

One API change reaches this repository.
`subscript_compiler::parse_import_specifiers` takes a `Profile` as
its second argument. `crates/typegpu-gen/src/library.rs` passes
`Profile::Default`, because library sources are trusted first-party
code. No fixture and no golden moved.

Evidence at `082657b`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
236 s wall on a warm build.

### Re-pin to `93a4041` (2026-09-21)

The workspace pin moves from `082657b` to `93a4041`. The subscript
range holds 13 commits. It removes the sandbox compile profile (§113,
which supersedes §109) and the compile thread (§114). A compile runs
on the thread of the caller. `93a4041` is the last commit in the range
that changes a crate. The `swc_ecma_parser` fork stays at `affcb6e`.

One API change reaches this repository.
`subscript_compiler::parse_import_specifiers` takes the source file
only, because `Profile` does not exist at this pin.
`crates/typegpu-gen/src/library.rs` returns to the one-argument call.
No fixture and no golden moved.

Evidence at `93a4041`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
242.8 s wall. The wall time includes a cold compile of the four
subscript crates.

### Re-pin to `2fa77ec` (2026-09-29)

The workspace pin moves from `93a4041` to `2fa77ec`. The subscript
range holds 75 commits, §115 through §130 and stdlib batches 1 to 5b.
The `swc_ecma_parser` fork stays at `affcb6e`.

Changes that reach this repository:

- §130: the value class decorator is `@ValueType`. `@CStruct` is S100.
  Every tracked file outside `specs/tracking/` uses the new spelling.
  The mirror and `lib/webgpu.ts` do not contain the decorator.
- §129: a program with several source files names its entry module.
  The harness and `subscript-typegpu-gen` mark the entry. The entry
  module exports functions only, so pipeline, render pipeline, and
  shell declarations are module-level `const` without `export`
  (PI1, RN1, K29 examples updated). The harness reads the host
  entries from `module.host_entries`.
- §125: callees and references carry a module symbol. The generator
  matches `Function.symbol` and `Global.symbol`, and WGSL and
  diagnostics use the source name. K14 Rev 9 rejects two program
  declarations or two value classes that share one source name.
  Fixtures: `k14-shared-source-name.ts`, `k14-shared-class-name.ts`.
  Red for the class case: before the check, the generator used the
  library `RandomF32` layout for a program `RandomF32` and emitted a
  three-argument call to a two-field constructor, with no diagnostic.
- §115: `Stmt::Using`, `Stmt::Try`, and `Stmt::Throw` exist. Every
  walker descends into them. A kernel rejects `throw` and `try` under
  K7 (fixtures `k17-throw.ts`, `k17-try.ts`).
- HIR: `ExprKind::JsonResultValue` is removed, and `ExprKind::Local`
  carries its type.
- §124: `ComputePipeline.guard` in `lib/typegpu.ts` copies
  `guardQueue` into a local before the null check and the loop.

No WGSL golden and no `.expected` golden moved.

Open: the shell scan in `crates/typegpu-gen/src/shell.rs` does not
visit lambda bodies, async call arguments, or template parts, so a
`wgslShell` call inside a lambda gets no K29 diagnostic. This
predates the re-pin.

Evidence at `2fa77ec`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
397.2 s wall on a warm build (harness `tests/main.rs` 348.9 s).

### Typed symbols: re-pin to `5c5ec98` (2026-09-30)

Request: the HIR carried §125 identities as text in `String` fields,
so a comparison with a source name compiled and missed at run time.
Evidence from the `2fa77ec` re-pin: `cargo check` found none of the
§125 breaks, the survey found them by reading, and a program
`RandomF32` resolved to the library class with no diagnostic. The
request went to subscript on 2026-09-29. It landed as §131 (`hir::Symbol`,
`ClassDef.symbol`), with no language change and no golden move.
The subscript range `2fa77ec..5c5ec98` also amends §130: `@CStruct`
is the general unknown-decorator S100.

Downstream changes: the generator and the harness tests compare
`Symbol` with `Symbol`, and read `source_name()` only for output
names. Schema, layout, and varyings lookups use `ClassDef.symbol`.
The text helpers that parsed identity markers are removed. Lookups
that stay by name: support-module import names (an import carries a
name only), WGSL struct text keyed by the output struct name, the
constructed matrix column class name in `typegpu-types.ts`, and the
library class classifications. K14 Rev 9 adds layout classes:
fixture `k14-shared-layout-name.ts`, red before the check (the support
module exported `BitonicSortResourcesResources` twice), green after.

Evidence at `5c5ec98`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
383.8 s wall on a warm build.

### Re-pin to `86fd064` (2026-10-01)

The workspace pin moves from `5c5ec98` to `86fd064`. The subscript
range holds 24 commits, §132 through §141. The `swc_ecma_parser` fork
stays at `affcb6e`. No source in this repository changes.

- §132, §133, §134, §138, §139, §140, §141: no source here uses the
  affected forms (no `Worker` containers, no `import type`, no
  top-level blocks, no regex literals).
- §135: the generic bodies in `lib/typegpu.ts` and `lib/typegpu-ui.ts`
  read no member of a type parameter. All 87 programs and examples
  check clean at the new pin.
- §136: every mirror constant is a small `uint64_t` value, and
  `tools/regen.sh` leaves no diff.
- §137: the lib import graph has no cycle and no module initializer
  prints. No golden moved.
- Rust API: `ExprKind::Lambda` gains `id`, and `Module.top_level` is
  in module run order. Both match sites use `..`, so the workspace
  compiles without an edit.

Evidence at `86fd064`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
407.7 s wall.

### Re-pin to `de41409`, and `==` / `!=` (2026-10-02)

The workspace pin moves from `86fd064` to `de41409`. The subscript
range holds §142 through §144. The `swc_ecma_parser` fork stays at
`affcb6e`. §142 and §143 need no source change here.

§144 makes `==` and `!=` legal, with the type rules, the result, and
the lowering of `===` and `!==`. Owner decision of 2026-10-02: every
script source in this repository writes `==` and `!=`. The change
covers `lib/`, `programs/`, `examples/`, test fixtures, script
sources in Rust tests, the `lib/webgpu.ts` emitter in
`crates/webgpu-gen/src/api.rs`, and the code quotes in `docs/`. The
diff is 1,272 changed lines, and each one differs from its old line
only by the operator spelling. `tools/gen-layout-vectors.mjs` is a
Node.js script and keeps `===`. No hygiene rule rejects `===`.

The library host-runner tests in `crates/typegpu-gen/tests/library`
link the newest harness rlib in `target/debug/deps`. Run alone after
a pin change, they use a stale rlib until a workspace build replaces
it. The gate is not affected.

Evidence at `de41409`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 286 passed, 0 failed, 1 ignored,
389.5 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `a502cf1`, through `5e708e4` (2026-10-05)

The workspace pin moves from `de41409` to `a502cf1`. The subscript
range holds §145 through §160. The `swc_ecma_parser` fork stays at
`affcb6e`. The intermediate pin `5e708e4` (§145 through §159) was
green but slow, so this commit carries both steps.

- §150: `ExprKind::Assign` gains `update`. The kernel emitter writes
  an assignment or an update only in statement position. An
  assignment or an update used as a value is now a K7 diagnostic
  (`kernel.md` Rev 16). Before the change, `res.output[index++] = v`
  emitted invalid WGSL with exit 0. The fixtures
  `k17-postfix-value.ts` and `k17-assignment-value.ts` record that
  red run and are green now.
- §158: `ExprKind::Unassigned` is the value of `let x: T;`. The
  kernel emitter writes `var x: T;`.
- §155: the checker enforces `private`. The scope lint check for
  `new UiRenderer` duplicated that rule and is removed. The fixture
  test now asserts the checker message (`ui.md` Rev 13).
- §160: checker performance only. No source change.

Evidence at `5e708e4`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 287 passed, 0 failed, 1 ignored,
1079.8 s wall.

Evidence at `a502cf1`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 287 passed, 0 failed, 1 ignored,
539.4 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `888b68d` (2026-10-05)

The workspace pin moves from `a502cf1` to `888b68d`. The subscript
range holds §161, a checker performance change. The
`swc_ecma_parser` fork stays at `affcb6e`. No source change.

Evidence at `888b68d`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 287 passed, 0 failed, 1 ignored,
489.9 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `41f593b` (2026-10-06)

The workspace pin moves from `888b68d` to `41f593b`. The subscript
range holds §162 and §163. The `swc_ecma_parser` fork stays at
`affcb6e`.

- §162: `hir::ExprKind::Local` gains a third field, the written
  annotation flag. The ten match sites in `crates/typegpu-gen` bind it
  as `_`. No behavior changes.
- §163: a null check of `xs[k]` does not narrow `xs[k]`. No source in
  this repository relies on that narrowing, and every program checks
  clean.

Evidence at `41f593b`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 287 passed, 0 failed, 1 ignored,
472.9 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `e8cf6e0` (2026-10-07)

The workspace pin moves from `41f593b` to `e8cf6e0`. The subscript
range holds §164 through §175. The `swc_ecma_parser` fork stays at
`affcb6e`. The workspace compiles without an edit: the new HIR forms
(`Lambda.is_async`, `TaskGroup`, `AsyncAll`, `ArrayClear`) reach this
repository only through `..` patterns and `_` arms.

- §167: async functions are first-class values. The checker still
  rejects an `async` kernel with S100, now as the function type
  mismatch that PI13 states. The fixture `pi13-async-kernel.ts`
  asserts the new message.
- §164, §166, §168 through §175: no source change. No `.expected`
  golden moved, so the §171 and §172 release changes do not alter
  program output.

Evidence at `e8cf6e0`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 287 passed, 0 failed, 1 ignored,
512.2 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `2867fd1` (2026-10-11)

The workspace pin moves from `e8cf6e0` to `2867fd1`. The subscript
range holds §176 through §189. The `swc_ecma_parser` fork stays at
`affcb6e`. The new crate `subscript-boundary` has no dependency, so
the `subscript-typegpu-webgpu-gen` closure still excludes
`subscript-compiler`.

- `Stmt::For.step` is now `Vec<Stmt>`. At the pin, `i++` and `i += 1`
  lower to one expression statement, and an empty step lowers to an
  empty list. An update of an indexed target with a computed index,
  for example `res.out[k + 0]++`, lowers to a `Let` and an expression
  statement. The kernel emitter accepts an empty step and one
  expression statement. Any other step is K7 (`kernel.md` Rev 17).
  The fixture `k7-for-step-statements.ts` records the red run.
- `Stmt::GeneratorForOf` is new. A kernel rejects it with K7. The
  fixture `k7-generator-for-of.ts` records the red run. The shell,
  pipeline, and render scanners and the harness walkers visit its
  subject and body.
- `Stmt::Using` gains `finalizer`. The scanners visit it.
- §179: the bindgen mirror records const members and const
  parameters. `tools/regen.sh` adds 59 `@subscript-c-member` and
  `@subscript-c-parameter` lines to
  `lib/subscript-typegpu.generated.d.ts`.

Evidence at `2867fd1`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 290 passed, 0 failed, 1 ignored,
475.7 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `8d99fe1` (2026-10-19)

The workspace pin moves from `2867fd1` to `8d99fe1`. The subscript
range holds §190 through §193. The `swc_ecma_parser` fork stays at
`affcb6e`. No source change.

- §193: `subscript-runtime` pins `icu_normalizer = "=2.2.0"`. The
  workspace lock held the icu crates at 2.3.0 through `url` and
  `idna`, so `cargo fetch` failed to resolve. A `cargo update -p`
  over `subscript-compiler` and the seven `icu_*` crates moves them to
  2.2.0.
- §190: the dev tier forks only a single-threaded process. The harness
  already runs each dev and ship tier in a child process of
  `subscript-typegpu-harness`, so no test reaches the rule 3 error.
- §191 and §192: no change here.

Evidence at `8d99fe1`: the first `tools/gate.sh --require-backend`
run failed one test, 128 passed, 367.9 s. The ship tier of
`b05-buffer.ts` in
`differential::every_program_is_deterministic_across_repeated_runs`
reported `clang: error: no such file or directory:` for
`target/ship-build/release/libsubscript_typegpu_facade.a`. The archive
existed after the run. The second run: `gate: green`, 290 passed, 0
failed, 1 ignored, 353.7 s wall. No WGSL or `.expected` golden moved.
The cause of the first failure is not measured. Open item: find the
writer that removes the facade archive while a ship child links it.

### Re-pin to `4352687` (2026-10-27)

The workspace pin moves from `8d99fe1` to `4352687`. The subscript
range holds §194 through §200. The `swc_ecma_parser` fork stays at
`affcb6e`. No source change.

- §195 and §196: `Type::Nullable` gains an `Absence` field (`Null` or
  `Undefined`). No match site in this repository names
  `Type::Nullable`, so the workspace compiles without an edit.
- §194, §197 through §200: no change here.

Evidence at `4352687`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 290 passed, 0 failed, 1 ignored,
360.8 s wall. No WGSL or `.expected` golden moved.

### Redundant code after the language changes (2026-10-27)

Two read-only surveys at pin `4352687` listed code whose reason is
gone. The owner chose three items.

- Generator checks that the checker makes unreachable: the omitted
  options argument (PI1, RN1, K29), a `workgroupSize` literal of the
  wrong length or unset, an unset shell `body`, and an unset render
  `format`. The checker rejects each case first
  (`check_argument_count`, `FixedArrayLiteralLength`, the required
  `!` member check). Each arm is now a K15 internal diagnostic. The
  `required` parameter of `descriptor_string` is removed.
- R39.8 closed: the five WebIDL namespaces are classes of
  `static readonly` constants (§71), and the singleton objects are
  removed. Read sites keep the spelling `GPUBufferUsage.STORAGE`.
- `hostOwnedGPUDevice` becomes the static factory
  `GPUHostOwnedDevice.create`, and the constructor is private
  (`window.md` W2 Rev 4). The fixture
  `crates/harness/tests/fixtures/runtime/host-owned-device-constructor.ts`
  shows that a direct `new` fails with the checker's private
  constructor diagnostic.

Open candidates from the surveys, not scheduled: parameter
properties (§198) for 310 constructors, inferred type arguments
(§149, §197) at about 250 call sites, `?.` calls (§82.3) at about 100
`dispose` sites, compound assignment (§82.1) at about 90 sites, and
the trailing fallback after an exhaustive enum switch in
`crates/webgpu-gen/src/api.rs` (§200, unprobed).

Evidence: `tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 292 passed, 0 failed, 1 ignored, 355.6 s wall. No WGSL
or `.expected` golden moved.

### The docs use the current forms (2026-10-27)

The owner asked that the code in `docs/` use the current language
forms. The docs quote ten programs and `examples/window-triangle`
byte for byte (EG9), so those sources changed with the docs:
`b02`, `b03`, `b04`, `b06`, `b10`, `b11`, `b12`, `b14`, `b22`, `x08`.
The forms are parameter properties (§198), inferred type arguments
(§149, §197), `?.` call statements (§82.3), and compound assignment
(§82.1). `README.md` follows the quotes. `pipeline.md` PI1, PI2
Rev 1, and PI3 Rev 2, and `render.md` RN1 and RN2, state the
inferred type arguments and the parameter property form.

`x08-live-reduction.ts` keeps `stride = stride / 2`, because
`stride /= 2` moves its WGSL golden. The other programs, the other
examples, and `lib/` keep their forms.

Evidence: `tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 292 passed, 0 failed, 1 ignored, 337.0 s wall. No WGSL
or `.expected` golden moved. `tools/window.sh
examples/window-triangle/main.ts --frames 30`: exit 0, no `FAIL`.

### The remaining programs and examples use the current forms (2026-10-28)

The owner asked that the other programs and examples follow the docs.
Forty of the remaining 44 programs and all 31 remaining examples
changed: 221 constructors use parameter properties, 182 sites drop an
inferred type argument, 112 sites use `?.` calls, and 36 sites use
compound assignment. `lib/` keeps its forms.

Sites that keep the old form: a type argument that no argument fixes
(`createBuffer<T>`, `Context.bytesOf`, `fromBytes`, `bytesInto`,
`workgroupArray<f32>`, texture construction, `UiState<f32>` with a
literal), `params.value = params.value + 7` in
`x12-live-uniform-reread.ts` (its WGSL golden moves), the checksum
expressions in `b23` and `b24` (operator order), `boids`
`velocity * MAX_SPEED / speed` (float order), and constructors that
also initialize other state.

Evidence: `tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 292 passed, 0 failed, 1 ignored, 332.6 s wall. No WGSL
or `.expected` golden moved. `tools/window.sh <example> --frames 30`
on the Metal backend: exit 0 with no `FAIL` for the 27 window
examples. The five examples with `main` and no `frame` entry
(`dispatch`, `matrix-multiplication`, `matrix-next`, `prefix-scan`,
`prng-cpu-gpu`) exit 1 under the window host, which needs the frame
entries.

### lib/ uses the current forms (2026-10-28)

The hand-written `lib/` sources and the `lib/webgpu.ts` emitter use
parameter properties (71 constructors), inferred type arguments (8
sites), and compound assignment (46 sites). Every export, public
signature, and field order is unchanged. Constructors that also build
state keep the old form, for example `Uniform`, `GPUDevice`, and
`ComputePipeline` (its field order differs from its parameter order).

Evidence: the first `tools/gate.sh --require-backend` run failed one
test, 129 passed, 325.8 s: the ship tier of `b11-texture.ts` reported
`ld: file cannot be open()ed, errno=2` for
`target/ship-build/release/libsubscript_typegpu_facade.a`. This is the
second occurrence (the first is at `8d99fe1`). The second run: `gate:
green`, 292 passed, 0 failed, 1 ignored, 335.4 s wall. No WGSL or
`.expected` golden moved. `tools/window.sh <example> --frames 30`: 27
window examples exit 0 with no `FAIL`.

Cause, measured: a fresh `cargo rustc --release -p
subscript-typegpu-facade` run replaces the uplifted
`target/ship-build/release/libsubscript_typegpu_facade.a` (its inode
changes from 151734270 to 151734393 with no rebuild). Each ship-tier
child process runs that command, so a child that links while another
child runs it can find no archive.

Fix: `build_staticlib` and `facade_link_inputs` in
`crates/harness/src/lib.rs` run the nested cargo command and copy the
archive under an exclusive lock on
`target/ship-build/link-archives.lock`. The copy goes to an immutable
content-keyed path under `target/ship-build/link-archives/`, and the
ship link reads that path. A process holds a shared lock on the
version it uses until it exits, and an unused version is removed, so
the directory holds one version per live archive content. Three unit
tests cover it: two show that the returned archive keeps its inode
after a later nested cargo run (red against the old code: the inode
changed), and one covers a content change, a version in use, and the
removal of an unused version. `target/ship-build` measured 255 MB
before and after a differential run. Windows is not run.

Evidence: `tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 295 passed, 0 failed, 1 ignored, 336.1 s wall.

### Re-pin to `c560df1` (2026-10-30)

The workspace pin moves from `4352687` to `c560df1`. The subscript
range holds §201 through §209. The `swc_ecma_parser` fork stays at
`affcb6e`.

- §203: `Stmt::DoWhile` is new. A kernel rejects it with K7
  (`kernel.md` Rev 18). The fixture `k7-do-while.ts` records the red
  run. Every statement walker visits its body and condition.
- §201: `ExprKind::Seq` is new. `push_sequence` in
  `compiler/src/check/expr/multi_argument.rs` produces it for a `push`
  of two or more values. A kernel rejects it with K9. Every expression
  walker visits its effects and value.
- §202, §204 through §209: no source change.

Evidence at `c560df1`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 297 passed, 0 failed, 1 ignored,
370.2 s wall. No WGSL or `.expected` golden moved.

### Re-pin to `1ffbb18` (2026-10-31)

The workspace pin moves from `c560df1` to `1ffbb18`. The subscript
range holds §210 through §212. The `swc_ecma_parser` fork stays at
`affcb6e`.

- §212: a generic call infers a type parameter from its contextual
  result type. This lands the change request of 2026-10-30. A
  `createBuffer` call drops its type arguments (`ergonomics.md` EG10
  Rev 3).
- §210, §211: ship-tier C emission only. No source change.

Evidence at `1ffbb18`, before the call-site change:
`tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 349 passed, 0 failed, 1 ignored, 380.8 s wall.
`tools/regen.sh` left no diff.

The 85 `createBuffer<T, GPUDevice>` and
`createBuffer<T, GPUHostOwnedDevice>` call sites write no type
arguments. 82 sites had a contextual type. 3 sites gain a
`Buffer<u32>` annotation. No site needs an explicit list. Evidence:
`tools/gate.sh --require-backend` with the yawgpu library,
`gate: green`, 349 passed, 0 failed, 1 ignored, 354.0 s wall. No WGSL
or `.expected` golden moved.

### Re-pin to `08a806f` (2026-11-01)

The workspace pin moves from `1ffbb18` to `08a806f`. The subscript
range holds §213 through §222. The `swc_ecma_parser` fork stays at
`affcb6e`.

- §218.1 rule 12a: a write through a value temporary is S100. It
  rejects `res.product[0].body[i] = v` in
  `examples/matrix-multiplication` and `examples/matrix-next`, because
  `res.product[0]` calls `get` and gives a copy (`pipeline.md` PI5
  Rev 3). `matrix-multiplication` has one writer and stores a changed
  copy. The tiled kernel of `matrix-next` has several writers, so it
  binds `MutStorage<f32>`.
- At the old pin the same form compiled and the host write had no
  reader, by §218.1 rule 12a. The `matrix-multiplication` host oracle
  then stays zero, which matches Noop. This reading of the old
  behaviour comes from the code and the rule text. It was not run.
- §213 through §217, §219 through §222: no source change. HIR gains
  `StrEq`, `StrNe`, and `ElementMove`. No kernel path takes them.

Evidence at `08a806f`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 349 passed, 0 failed, 1 ignored,
393.6 s wall. `tools/live.sh` on Metal: 1 passed, 148.8 s wall.
`tools/regen.sh` left no diff. The first gate run failed 3 tests on
the two examples above. No WGSL or `.expected` golden moved.
`tools/example.sh` on Metal prints `check:product pass`,
`check:naive pass`, and `check:tiled pass`.

### Re-pin to `b9bef6f` (2026-11-09)

The workspace pin moves from `08a806f` to `b9bef6f`. The subscript
range holds §223 through §246. The `swc_ecma_parser` fork stays at
`affcb6e`.

- §243 rule 2: a function with fewer parameters is accepted at a
  function-type place, through an adapter lambda in HIR. The
  generator gave the wrong K1 text "pipeline kernel is not a named
  function" for `k1-parameter-count.ts`, and
  `rejections::every_fixture_is_red_with_rule_and_owner` failed.
  Owner decision, 2026-11-09: the shape may change. A kernel, a
  vertex entry, and a fragment entry now declare only the parameters
  that they read (`kernel.md` K1 Rev 1). `programs/b26-fewer-parameters`
  proves the compute, two-layout, and render forms and the host lane.
  59 entries in 29 examples drop unread trailing parameters.
- §240 rule 2: a kernel with a value result passes the checker. The
  generator rejects it with K1 and names the result type
  (`pipeline.md` PI13 Rev 2, `pi13-return-kernel.ts`, red run
  recorded by the coding agent: 0 passed, 1 failed).
- §223, §224: a host entry during a host entry traps. The window host
  calls its exports from the event loop, and no facade callback calls
  script code, so no path reaches the trap.
- §225 through §242, §244 through §246: no source change.

Evidence at `b9bef6f`: `tools/gate.sh --require-backend` with the
yawgpu library, `gate: green`, 354 passed, 0 failed, 1 ignored,
373.2 s wall. `tools/live.sh` on Metal: 1 passed, 151.8 s wall. The
window smoke on Metal: 27 examples exit 0 with no FAIL line, and the
5 examples with no `frame` export exit 1. `tools/example.sh` on
Metal: `check:dispatch pass`, `check:product pass`,
`check:naive pass`, `check:tiled pass`. No existing WGSL or
`.expected` golden moved.

## R41 — a stored device for the guard staging buffers (2026-11-13)

Status: landed in subscript as §274 (`8638c8d`, option 2: a capturing lambda that escapes owns
its environment). A field of interface type stays rejected (C24).

PI15 Rev 4 needs `ComputePipeline` to create one staging buffer per guarded dispatch. The
pipeline has no device. `createComputePipeline<D extends GPUDeviceCreation>(device: D, ...)`
accepts both device classes through a type parameter. At pin `b9bef6f`, three forms fail:

- A `GPUDevice` parameter rejects `D`: `error[S100]: type mismatch: the argument expects
  `GPUDevice`, got `D``.
- A `GPUDeviceCreation | null` field: `error[S100]: interface `GPUDeviceCreation` is a
  constraint only; write a type parameter `T extends GPUDeviceCreation`` (collisions.md C24).
- A stored lambda that captures a `const` copy of the device: `error[S009]: value of type
  `ComputePipeline` may capture at return` (collisions.md C5).

Consequence: the only library-side form is a generic `ComputePipeline<D>`. That changes every
annotation of the public type in programs, examples, and generated code. The owner chose the
language route on 2026-11-13.

Requested change, either one is sufficient:

1. A value of an interface type in a field, with a run-time class dispatch (C24).
2. A stored capturing lambda whose captures are owned handles or values copied at creation (C5).

Acceptance: PI15 Rev 4 compiles with the pipeline holding the device, with no generic
parameter on `ComputePipeline`.

### Re-pin to `8638c8d` (2026-11-13)

59 subscript commits, §247–§274. §274 closes R41. §247 names the dropped handle: an async
function in a `void` callback place is now S013, not S100. The reject fixture
`pi13-async-kernel` changes its expected rule and message. No other source changes.
Evidence: `tools/gate.sh --require-backend` green, 395 s, 359 passed, 1 ignored (live).

### Re-pin to `8a36c8c` (2026-11-14)

Four subscript commits, §275: a Worker Context spawns no Worker. No source change here.
Evidence: `tools/gate.sh --require-backend` green, 414 s, 358 passed, 1 ignored (live).

### Re-pin to `f8e6d15` (2026-11-15)

36 subscript commits, §276–§293: test and gate scheduling (§276–§283) and lambda rules
(§284–§293: self-calls, void result inference, async void lambdas, defaults, one environment
per group). No source change here.
Evidence: `tools/gate.sh --require-backend` green, 418 s, 358 passed, 1 ignored (live).

### Re-pin to `9db9f08e` (2026-11-20)

105 subscript commits, §294–§341. §341 moves the subscript front end
from `swc_ecma_parser` to the `oxc` fork
https://github.com/infosia/oxc (`43ad6ed`); subscript no longer pins
`serde`, so this workspace drops its exact `serde` pin. Source changes
here: `hir::ExprKind::Global` carries a shared-storage flag (§304,
§322), so seven patterns in `crates/typegpu-gen/src/kernel.rs` and two
in `crates/harness/tests/simulate/mod.rs` take `, _`; the bindgen
output gains `order=count-first` on each `const=true` member and one
new `bindGroupLayouts` annotation (§324, §325), so
`lib/subscript-typegpu.generated.d.ts` is regenerated
(`tools/regen.sh`).
Evidence: `tools/gate.sh --require-backend` green, 636 s, 358 passed,
1 ignored (live).

### Re-pin to `ca3fc9ed` (2026-11-20)

One subscript commit: two Windows path defects in the §276 and §340 tests.
The only crate change is a JIT error message in `codegen/src/jit/output.rs`.
No source change here. The `oxc` and `regress` fork revisions are unchanged.
Evidence: `tools/gate.sh --require-backend` green, 477 s, 358 passed, 1 ignored (live).

### Re-pin to `072bfb54` (2026-11-22)

Sixteen subscript commits, §342–§346. A `Context` collects automatically by
default (§342). W001 is retired (§343). §344–§346 correct the collection.
`Expr::flow_leaves` is removed. This repository does not call it.
No source change here. The subscript `Cargo.lock` is unchanged.
Evidence: `tools/gate.sh --require-backend` green, 468 s, 358 passed, 1 ignored (live).

### Re-pin to `bd817069` (2026-11-22)

Sixteen subscript commits, §347–§350. A collection reclaims a completed
task that only unreachable objects hold (§348). A Worker has an awaitable
receive (§349). `Promise.race` lands (§350). `ExprKind::AsyncAll` gains a
`mode` field and `WorkerFn` gains `Receive`. This repository reads neither.
No source change here. The subscript `Cargo.lock` is unchanged.
Evidence: `tools/gate.sh --require-backend` green, 512 s, 358 passed, 1 ignored (live).

### Re-pin to `31e14f1c` (2026-11-23)

Eleven subscript commits, §351–§353. A return into a recursion reaches a
poll before it allocates (§351). A generator resume is a call in the poll
graph (§352). A host reads the count and the time of collections (§353).
`ReloadSession` gains `live_bytes`, `collection_stats`, and
`reset_collection_stats`. This repository calls none of them.
No source change here. The subscript `Cargo.lock` is unchanged.
Evidence: `tools/gate.sh --require-backend` green, 497 s, 358 passed, 1 ignored (live).

## R42 — module imports across directories (2026-11-23)

Closed by subscript §354 at `ddc0f0e2` (see the re-pin below). A module specifier is a name in one flat namespace, so
`./sub/x` and `../sub/x` are S100 even when the file exists
(measured with the subscript CLI at `75f49b2a`). The request asks for
importer-relative specifiers, the entry-relative path as the module
key, and one public resolver for the checker, the CLI, and downstream
loaders. The request text is `REPORT-import.md` in the subscript
repository. The evidence and the P18 consequence are in
`specs/tracking/p18-game-integration.md`.

### Re-pin to `ddc0f0e2` (2026-11-23)

Three subscript commits, §354: a module is keyed by its path, a
relative specifier resolves against the importer, and the compiler
exports `module_key` and `resolve_module_specifier`. This closes R42.
A program whose files share one directory keeps its keys, names, and
output, so no source change is needed here. P19 adopts the resolver
(`specs/tracking/p19-module-paths.md`). The subscript `Cargo.lock` is
unchanged.
Evidence: `tools/gate.sh --require-backend` ran 513 s. Every test
passed: 364 passed, 1 ignored (live). The final hygiene step failed on
the uncommitted P19 spec text, which spelled two `..` segments in a
row. After the spec fix, `tools/hygiene.sh` alone exits 0.

### Re-pin to `d7ecb78a` (2026-11-23)

One crate-changing subscript commit, §355: a garbage-collection mark
finds the block of a word in constant time. The change is in
`runtime/src/context` only, and no public API changes. No source
change is needed here. The `Cargo.lock` diff moves only the five
subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 521 s, 384 passed,
1 ignored (live). The `api/mod.rs` panics are the expected panics of
the trap tests.

### Re-pin to `36c9e11b` (2026-11-25)

Two crate-changing subscript commits. §356 runs the mark of a
collection in steps, and §357 runs the sweep of a collection in steps.
The changes are in `runtime` and `codegen`: the ship-tier C gains mark
barrier points. The compiler and the bindgen crates do not change, so
no source change is needed here. The `Cargo.lock` diff moves only the
five subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 515 s, 384 passed,
1 ignored (live). The `error[S100]` lines and the `api/mod.rs` panics
in the log come from the tests that expect a red.

### Re-pin to `9b8e2d15` (2026-11-27)

Two crate-changing subscript sections. §358 lets `Context.free`
release an array. §359 makes a filter of a new array write into the
buffer of that array. Both sections add behavior, and no source change
is needed here. The `Cargo.lock` diff moves only the five subscript
packages.
Evidence: `tools/gate.sh --require-backend` green, 521 s, 384 passed,
1 ignored (live).

### Re-pin to `9033a2dd` (2026-11-28)

One crate-changing subscript section. §360 lets the type argument of
`Context.bytesOf`, `Context.bytesInto`, and `Context.fromBytes` be a
scalar. The section answers a proposal from this project of the same
day: at `9b8e2d15` the checker rejected `Context.fromBytes<u32>` with
S100, and a program wrapped one scalar in `FixedArray<S, 1>`.

Source change: 12 calls in 10 files take the scalar form (7
`bytesOf`, 5 `fromBytes`, over `u32`, `f32`, and `f16`):
`lib/typegpu.ts`, `programs/b12-readback.ts`,
`programs/b22-first-program.ts`, `programs/x15-live-shell.ts`,
`programs/x17-live-indirect.ts`, `programs/x21-live-read-storage.ts`,
`programs/x23-live-texture-array.ts`, `examples/bitonic-sort/main.ts`,
`examples/prefix-scan/main.ts`, and the quote in
`docs/first-gpu-program.md`. The other 91 calls with a `FixedArray`
type argument hold more than one element or a class element. No
output golden and no WGSL golden moved. No test held the old S100
text. The `Cargo.lock` diff moves only the five subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 677 s, 450 passed,
1 ignored (live). The previous row is 536 s. The run compiled the
subscript crates at the new pin, and a second cargo process ran at
its start. `tools/live.sh` on Metal: 1 passed, 221 s.

### Re-pin to `0f0c1e58` (2026-12-04)

The pin moves over §362 to §400. Two sections change the crates that
this project uses.

- §387 adds the field `reference_writes: Vec<String>` to
  `hir::ExprKind::Call`. The field lists the bindings that a called
  lambda writes. The generators do not use it. All 49 `ExprKind::Call`
  patterns in the workspace now name it as `reference_writes: _`.
  Before the change, 33 patterns failed with E0027 (26 in
  `crates/typegpu-gen/src`, 7 in `crates/harness/tests`).
- §364 to §369 give a mirror constant the type of its C declaration.
  At `0f0c1e58`, the checker rejected the 31 integer constants of
  `lib/subscript-typegpu.generated.d.ts` with S100. The regenerated
  mirror declares each one as `declare const X: T & V;`. The names
  and values do not change.

No output golden and no WGSL golden moved. The `Cargo.lock` diff moves
only the five subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 727 s, 454 passed,
1 ignored (live). The previous row is 677 s. The run compiled the
subscript crates at the new pin.

### Re-pin to `b714788d` (2026-12-04)

The pin moves over §401 to §405. No section changes the HIR or the
bindgen output, and no source change is needed here. The `Cargo.lock`
diff moves only the five subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 518 s, 468 passed,
1 ignored (live). The previous row is 741 s (the P25 close).

### Request: an absent value-typed argument (2026-12-05)

Filed in the subscript repository as a request report. At `b714788d`,
`size?: u64` fails with S012, and `size: u64 | null = null` fails with
S011 ("unions are limited to `Ref | null`"). `GPUQueue.writeBuffer`
(J15) uses a sentinel default for `size` until the language accepts
one of the two spellings. Closed by §406 at `525f516d`: the optional
parameter `size?: u64` with the presence test `size === undefined`.
`T | null` for a value type stays S011. J15 Rev 1 adopts the form.

### Request: a bare specifier for a host-registered module (2026-12-05)

Filed in the subscript repository as a request report. Source: a
downstream request of 2026-12-05. A library directory that two
applications share cannot import the registered modules, because
§354 rule 3 resolves no bare specifier and LB5 rule 3 keys the
registered modules in the entry directory. The proposal: the host
registers bare names, and a registered bare specifier names the file
with that key from every directory.

The subscript side declined the request at `b714788d`. A relative
specifier resolves against the importer (§354 rule 2), and the host
selects the name of each file (§354.4 item 2). So a loader that keys
the registered modules in one fixed directory gives one relative path
from each library directory. A bare specifier also fails `tsc` with
TS2307. LB5 adopts the fixed directory. Closed.

### Re-pin to `525f516d` (2026-12-05)

The pin moves over §406, an optional parameter of a value type. No
source change is needed here, and no output golden or WGSL golden
moved. The `Cargo.lock` diff moves only the five subscript packages,
and `tools/regen.sh` moves the same packages in the archive lock.
Evidence: `tools/gate.sh --require-backend` green, 527 s, 480 passed,
1 ignored (live). The previous row is 559 s (the P30 close).

### Re-pin to `b7d6e788` (2026-12-06)

The pin moves over §407, a nullable form of a string-literal alias,
and a Linux gate record. No source change is needed here, and no
output golden or WGSL golden moved. The `Cargo.lock` diff moves only
the five subscript packages, and `tools/regen.sh` moves the same
packages in the archive lock. Evidence: `tools/gate.sh
--require-backend` green, 669 s, 498 passed, 1 ignored (live). The
previous row is 632 s (the P33 close).

### Request: a nullable `@ValueType` result (2026-12-06)

Sent 2026-12-07 as a report in the subscript checkout. We measured
it on subscript `fdd785fa` with the `subscript` CLI. A minimal
`@ValueType` result gives the same S011. The same file with no
`@ValueType` line passes. J19 rule 3 types `GPUAdapter.tiledCapabilities()` as
`GPUTiledCapabilities | null`, a `@ValueType` record. subscript at
`b7d6e788` rejects a `@ValueType` source class in a `T | null` result
(S011, measured in P37). The API layer exports `GPUTiledCapabilities`
as a type alias of the boundary class
`SubscriptTypegpuTiledCapabilities`, so a script can name the
substrate class (invariant 8). The proposal: a `@ValueType` class has
a nullable form, as a boundary value class has. A reference class
also avoids S011 (`GPUSupportedLimits` uses it), so the cost of no
change is small.

The request is answered by §409 (subscript `a92010d2`): a value class
has a nullable form, a source `@ValueType` class too.

### Re-pin to `a92010d2` (2026-12-07)

The pin moves over §408, the exponent of a fixed-digit number text,
and §409, a nullable form of a value class. §409 adds the field
`box_fill` to `ExprKind::Call`. Each of the 54 `ExprKind::Call`
patterns under `crates/` now names `box_fill: _`. No output golden or
WGSL golden moved, and `tools/regen.sh` gives no diff. The
`Cargo.lock` diff moves only the five subscript packages. Evidence:
`tools/gate.sh --require-backend` green, 759 s, 517 passed, 1 ignored
(live). The previous row is 1150 s (the P40 close).

### Re-pin to `48ec01ea` (2026-12-07)

The pin moves over §410, an array extension that copies its range
once. No source change is needed here, and `tools/regen.sh` gives no
diff. The `Cargo.lock` diff moves only the five subscript packages.
Evidence: `tools/gate.sh --require-backend` green, 779 s, 518 passed,
1 ignored (live). The previous row is 745 s (the P41 close).
