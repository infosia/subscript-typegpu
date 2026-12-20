# Project status

Updated 2026-09-05.

| Phase | Status | Close |
|---|---|---|
| P0 seed and generator import | COMPLETE | `5f6840b`, 2026-08-22 |
| P1 schemas and layout | COMPLETE | `0e0156c`, 2026-08-22 |
| P2 compute kernels | COMPLETE | `0e0156c`, 2026-08-22 |
| P3 render | COMPLETE | `b32f14a`, 2026-08-23 |
| P4 kernel depth | COMPLETE | `ea25b01`, 2026-08-23 |
| P5 textures and samplers | COMPLETE | `3d9d988`, 2026-08-23 |
| P6 ergonomics and diagnostics | COMPLETE | `4c2eff8`, 2026-08-23 |
| P7 the CPU lane | COMPLETE | `167d34e`, 2026-08-23 |
| U0 the ui contract (branch `imgui`) | COMPLETE | `a0934c4`, 2026-09-05 |
| U1 the ui core and `b23-ui-core` (branch `imgui`) | COMPLETE | 2026-09-05, `specs/tracking/imgui.md` |
| U2 the ui renderer, `b24-ui-render`, `x24-live-ui` (branch `imgui`) | COMPLETE | `b5a4e1b`, 2026-09-05 |
| U3 optional input entries, `examples/ui-demo` (branch `imgui`) | COMPLETE | 2026-09-05, `specs/tracking/imgui.md` |
| U4 documents, comments, the whole-branch review (branch `imgui`) | COMPLETE | `b0922c7`, 2026-09-05 |

Numbers at `42ecb7f`: 233 tests in six executables, 28 programs
(`a01`–`a05`, `b01`–`b11`, `x01`–`x12`), 157 facade exports all
reached, the live lane green on yawgpu Metal and on Dawn with the
kernel bodies as the oracle for `x01`–`x04` and `x09`, the gate 86 s
after a generator change and 84 s after a program change (budgets
240 s and 120 s), the cold build 45 s (budget 480 s).

Subscript requests this project made and that landed: R33
(`@CStruct({ align })`), R34 (`Context.bytesOf`, `bytesInto`,
`fromBytes`), R35 (`check_program_with`, the discovery check). The
pin is `bb9dadc`.

Defects the live lane found that naga did not report: the barrier
after a non-uniform early return (P4, K22 Rev 1 and Rev 3) — both
backends rejected it at shader-module creation, and PI14 now makes
such a rejection visible.
Defects the phase reviews found that the gate could not see: the
operator precedence after a method lowering, the `?:` lowering in a
loop condition (P2), the duplicated `@builtin(position)` (P3), the
kernel local that shadowed a binding (P5), the README's backend
values (P6).

Open items carried in the blocks: RN8's multiple targets, TX1's
integer sample types and formats, a phased `simulateCompute` for
barrier kernels (CL2), render pipelines beyond one group (TX2).
Every planned phase is complete. The retrospective review ran at
`82175df` (`specs/tracking/retrospective.md`): CRITICAL 0, MAJOR 2,
MINOR 12, the contract side resolved at `09dd4be`, the code side at
`c0ebfed`. Live at `c0ebfed`: Metal ok 27.25 s, Dawn ok 24.42 s,
`x01`–`x12` `PASS` on both.

## PI14 round (2026-08-23)

Every program now pushes a `validation` error scope before its first
creation call and pops it after the last (PI14). `x13-live-rejection`
submits a non-uniform-barrier module as raw WGSL and passes when the
popped error names uniform control flow. Evidence: `tools/gate.sh
--require-backend` green, 89 s, 234 passed, 1 ignored (live). Live
lane `tools/live.sh`, x01–x13 PASS: Metal (yawgpu) 28.59 s, Dawn
26.11 s. Goldens unchanged.

## P8 — library breadth, slice 1 (2026-08-23)

`Buffer<T>.read` and `readOne` own the staging buffer (BF9 Rev 1,
on subscript R36 at `ac9436f`), BF10 usage traps, componentwise
vector builtins (K25 Rev 1), `Vec*b` with comparisons and `select`
(K26), in-order swizzle methods and `From`/`Splat` factories (K27).
Programs `b12-readback`, `b13-vector-builtins`,
`x14-live-vector-builtins`. Phase review: 1 CRITICAL (`smoothstep`
argument order, shared by host body and emission) / 3 MAJOR / 14
MINOR, all closed. Evidence: gate green 235 passed 114 s; live
x01–x14 PASS on Metal 35.55 s and Dawn 32.88 s. Record:
`specs/tracking/p8-library-breadth.md`.

## P8 — library breadth, slice 2 (2026-08-23)

WGSL shells with host bodies and `naga` attribution (K29–K31), guarded
dispatch as a runtime-owned `guard` layout entry (PI15), indirect
dispatch and the argument schemas (PI16, PI17), `indexFormat` on the
render spec (RN18), cull proven live (RN19), one module order (K14
Rev 5), four-byte alignment traps (BF2 Rev 1). Programs `b14`–`b17`,
`x15`–`x18`. Phase review: 1 CRITICAL (a barrier inside the injected
guard) / 7 MAJOR / 15 MINOR, all closed. Evidence: gate green 240
passed 146 s; live x01–x18 PASS on Metal 47.17 s and Dawn 43.50 s.
Record: `specs/tracking/p8-library-breadth.md`.

## P9 — the window host (2026-08-23)

`crates/window`: a winit host that owns the window, the surface, the
instance, the device, and the loop, and calls `init`, `frame`, and
`shutdown` on a script (W1–W13). The surface family is a generated
Rust-only module resolved on first use (L14, F23). `examples/window-triangle`
and `tools/window.sh`. Phase review: 1 CRITICAL (`await_future` on a
failure status) / 4 MAJOR / 14 MINOR, all closed, plus one measured
regression (the host compiled without the support module) closed by
one shared program loader. Evidence: gate 246 passed 168 s; `--frames
120` on Metal and Dawn; the owner's interactive Dawn run. Record:
`specs/tracking/p9-window.md`.

## P10 — the example ports; P11 — the feature gaps (2026-08-25)

P10: twenty TypeGPU example ports under `examples/` (EX1–EX7), the
sdf and noise library modules, every windowed port visually passed
by the owner, and the survey of all 77 upstream examples. P11: the
four planned gap slices — texture upload and strip, pointer input,
read-access storage textures, blending — each proven by a `b` and
an `x` program. The emitter gained three Tint-compatibility rules
the examples surfaced (literal suffixes, the `i32` minimum
spelling, logic parentheses), and T18's bounded worker pool cut the
full gate from 214 s to 106 s. Records:
`specs/tracking/p10-examples.md`, `specs/tracking/p11-feature-gaps.md`,
`specs/tracking/build-time.md`.

## P12 — the TypeGPU spelling parity (2026-08-25)

EG11 fixes the authored spelling. The index form replaced `get(i)`
and `set(i, v)` on `Storage`, `MutStorage`, and `WorkgroupArray`
everywhere, and the vector factory family took the `vec` root that
TypeGPU uses. The measurement behind the scope is the table in
`specs/tracking/p12-spelling.md`: it names the subscript rule that
forces every divergence the change did not close. Two rules now hold
the spelling: T20 gates the authored form in `programs/` and
`examples/`, and T21 pins the two forms to one WGSL. Phase review: 1
MAJOR (the sweep erased the only proof of that equality) and 12
MINOR, all closed. Evidence: gate green with the backend, 256
passed, 1 ignored, 116 s, every `.wgsl` and `.expected` golden
byte-identical, live green on Metal 67.49 s. Record:
`specs/tracking/p12-spelling.md`.

## P13 and P14 — the accessor spelling (2026-08-25)

subscript R37 landed a named accessor on this project's request. The
record is `specs/tracking/accessor-request.md`.

P13 moved the TypeGPU layer: `Uniform`, `PrivateVar`, and
`WorkgroupVar` take the accessor `$`, and every swizzle is a read
accessor. The index families kept `get(i)` and `set(i, v)`, which
subscript's index signature needs.

P14 moved the WebGPU layer: 14 IDL attributes generate as read
accessors, and the 14 deviation rows that claimed "user-defined
accessors are unavailable" left the policy. 157 sites became
property reads. `GPUHostOwnedDevice.queue()` stays a method, because
it returns a new owned wrapper per call.

Both phases held every `.wgsl` and `.expected` golden byte-identical,
which is the proof that the checker rewrite feeds the emitter the
call HIR it already read.

The two reviews found one defect class twice: a caller disposed a
queue wrapper the owned device owns. Three examples and
`createComputePipeline` did it. PI15 Rev 2 makes the ownership
explicit, and a test facade makes the release observable.

Evidence: gate green, 258 passed, 1 ignored, 144 s; live green on
Metal 89.70 s; four window smokes at `--frames 30`.

## P15 — the example ports, round 2 (2026-09-01)

Eight ports and two library modules: `trippy-raymarching`,
`disco`, `perlin-noise`, `bitonic-sort` with `lib/typegpu-sort.ts`,
`prefix-scan`, `oklab` and `box-raytracing` with
`lib/typegpu-color.ts`, and `stable-fluid` behind the rgba16float
probe. Kernels defined in a library module compile through
`computePipeline` imports. The emitter gained two
Tint-compatibility rules: K14 Rev 7 (bitwise-arithmetic
parentheses, measured on Metal) and K14 Rev 8 (bitwise pairs, from
the WGSL grammar *(docs)*). `specs/blocks/library.md` LB1-LB4
holds the module contract. Phase review: 0 CRITICAL, 4 MAJOR, 20
MINOR, all closed. Evidence: gate green, 261 passed, 1 ignored,
186.25 s, `prefix-scan` byte-exact on Metal, every windowed port
visually passed. Records: `specs/tracking/p15-examples.md`,
`specs/tracking/build-time.md`.

## P16 — texture arrays and the radiance cascades (2026-09-01)

TX13 and TX14 behind a probe: three array wrappers, the generator
emission, layer diagnostics with demonstrated reds,
`b22-texture-array`, and `x23-live-texture-array` in the live
lane. Three ports: `jump-flood-voronoi` (a two-layer payload
ping-pong), `radiance-cascades` with
`lib/typegpu-radiance-cascades.ts` (the sizing, tiling, interval,
and merge math as K2 helpers — the upstream slots resolve at
compile time), and `radiance-cascades-drawing` (brush to
jump-flood SDF to cascade lighting). Phase review: 0 CRITICAL, 4
MAJOR, 9 MINOR, all closed. The owner's visual run found one
defect the gates cannot see: a `@CStruct` parameter binds by
copy, so a drag helper edited a copy — fixed on the stored field
chain, and escalated as R38. Evidence: gate green, 264 passed, 1
ignored, 202.71 s, every port visually passed. Records:
`specs/tracking/p16-texture-arrays.md`,
`specs/tracking/cstruct-mutation-request.md`,
`specs/tracking/build-time.md`.

## P17 — the current language in kernels and the device constraint (2026-10-30)

Slice 1 fixed three silent kernel miscompiles (the loop-form `for`
step, schema construction, `#name` schema fields). Slice 2 brought
`do…while`, logical assignment, scalar `Math` in the cast form,
enums (K32), and emitter-named helpers (K33: generic instances,
value-class methods, local functions, interface-constrained calls)
into kernels, with `b25-kernel-forms` and the live
`x25-live-kernel-forms`. Slice 3 made both device classes implement
`GPUDeviceCreation` and removed the `*Host` helper variants. Phase
review: 1 MAJOR and 8 MINOR, the MAJOR and seven MINOR closed, one
MINOR recorded open. Evidence: gate green, 349 passed, 1 ignored,
518.7 s; live lane green on Metal; 27 window examples smoke-green.
Open: the contextual result-type inference request to subscript (the
`createBuffer<T, D>` call sites). Record:
`specs/tracking/p17-kernel-forms.md`.

## P18 — application modules and typed depth state (2026-11-23)

A downstream game report found two blocks before device creation.
Slice 1 (LB5 Rev 1): the loaders read `./<name>` application modules
from the entry's directory for both tiers, the generator CLI, and the
window host, with `b28-app-modules` and its `m28` modules. Subscript
keys modules in one flat namespace, so subdirectory imports wait on
change request R42. Slice 2 (RN22): `RenderPipelineSpec` carries
`depthStencil`, with `b29-depth` and the live `x27-live-depth`. Phase
review: 2 MAJOR and 11 MINOR, all closed. Evidence: gate green, 364
passed, 1 ignored, 555 s; live lane green on Metal; `triangle` and
`ui-demo` smoke-green. Record: `specs/tracking/p18-game-integration.md`.

## P19 — module paths (2026-11-23)

Subscript §354 keys a module by its path (R42). LB5 Rev 2 adopts the
subscript resolver: `./` and `../` specifiers resolve against the
importer, the root moves up as `subscript run` does, and the library
and the support module sit in the entry's directory. Two application
helpers with one name get `<name>_<key>` WGSL names, and other name
clashes are K14. `b30-module-paths` with `m30/` covers subdirectories.
Phase review: 5 MAJOR and 10 MINOR, all closed. From this phase on,
the coding agent runs targeted tests only, and one full gate runs at
phase end. Evidence: gate green, 380 passed, 1 ignored, 494 s;
`triangle` and `ui-demo` smoke-green. Record:
`specs/tracking/p19-module-paths.md`.

## P20 — UI quads write in place (2026-11-23)

A downstream game report measured a per-quad allocation in
`UiRenderer.quad`. UI15 Rev 7: the builder grows the retained array
with zero bytes and writes each quad with `Context.bytesInto`. `b24`
checks growth and reuse, and its vertex checksum is unchanged. Ship
tier, 480 frames of 512 rects: median 66 ms before, 29 ms after, with
identical bytes. Phase review: 1 MAJOR (the evidence), closed, and
4 MINOR (1 fixed, 3 accepted). Evidence: gate green, 380 passed,
1 ignored, 479 s. Record: `specs/tracking/p20-ui-quad-bytes.md`.

## P21 — sharp UI text (2026-11-23)

The window host passes the scale factor through the optional `scale`
entry (W2 Rev 6). The UI lays out in logical pixels, and `uiScissor`
maps clips to physical pixels (UI15 Rev 8). `crates/ui-atlas`
rasterizes Roboto Medium at twice the logical size into a 4-bit run
encoded atlas, sampled with a linear filter (UI2 Rev 3). The atlas
string has no measurable compile cost. Phase review: 2 MAJOR and
7 MINOR, the MAJOR findings closed. Evidence: gate green, 384 passed,
1 ignored, 499 s; live green on Metal, 196 s; the owner's window run
on a scale-2 display. Open: scale 1 visual check, Windows
regeneration. Record: `specs/tracking/p21-sharp-ui-text.md`.

## P22 — parameter propagation (2026-11-28)

An audit at `e758f5d` traced values from each public entry to their
use and listed ten candidates. Seven were generator or library
defects: a default parameter lost at the call (K34), a struct behind
a `FixedArray` not declared (K14 Rev 10), one field name in two
groups (PI6 Rev 1), a mapped read at an offset that is not a
multiple of 8 (BF3 Rev 1), and three evaluation-order cases (K35).
Owner decisions: one `render` per renderer per submit is a contract
(UI15 Rev 10), and a wheel delta is in surface pixels (W3 Rev 4,
UI17 Rev 3). The sampler LOD clamp is not a defect on a one-level
host texture (CL5 Rev 2, `x29`). No existing WGSL golden moved.
Phase review: 2 MAJOR, 1 unverified, and 9 MINOR. The MAJOR findings
and 8 MINOR are closed. Evidence: gate green, 417 passed, 1 ignored,
525 s; live green on Metal, 207 s; `ui-demo` smoke-green. Open: a
helper that assigns to a parameter. Record:
`specs/tracking/p22-parameter-propagation.md`.

## P23 — written parameters (2026-11-28)

A helper that wrote a parameter emitted a write to an immutable WGSL
parameter with no diagnostic. K8 Rev 1: a written parameter emits as
`_g_parameter_<name>` and a `var` copy at the start of the function.
A write to an invocation builtin is a K8 diagnostic. No existing
WGSL golden moved. Phase review: 3 MAJOR and 5 MINOR, all closed.
Evidence: gate green, 434 passed, 1 ignored, 547 s; live green on
Metal, 218 s. Open: a `Mat2x2f` field emits as a WGSL member. Record:
`specs/tracking/p23-written-parameters.md`.

## P24 — matrix columns (2026-11-28)

A field `c<i>` of a library matrix emitted as a WGSL member, and
`naga` rejects it with `invalid field accessor`. K36: the field
emits as `<matrix>[<i>u]`, for a read and for a write. No committed
program held the form, and no existing WGSL golden moved. Phase
review: 1 MAJOR and 6 MINOR, all closed. Evidence: gate green, 450
passed, 1 ignored, 536 s; live green on Metal, 221 s. Record:
`specs/tracking/p24-matrix-columns.md`.

## T24 — the gate audits the lockfile (2026-11-29)

Owner decision: `tools/gate.sh` runs `cargo audit` after
`tools/hygiene.sh`, with the rules of subscript's gate. Contract:
`specs/blocks/testing.md` T24 and T14 Rev 1.

Red, script: the four cases of `gate` failed against the script of
`fe1540e` (0 passed, 4 failed). The command log of case (a) ended at
`hygiene`. The other three cases printed `gate: green`.

Red, lockfile: at `fe1540e` the command of T24 rule 1 exited 1 with
`error: 2 vulnerabilities found!`. Both are in `quick-xml` 0.39.4:
RUSTSEC-2026-0194 and RUSTSEC-2026-0195. The path is `winit` 0.30.13
to `wayland-scanner` 0.31.10, a procedural macro for Linux targets.
`cargo update -p wayland-scanner` moved `wayland-scanner` to 0.31.11
and `quick-xml` to 0.41.0. The command then exited 0.

Four informational advisories stay, and T24 rule 4 does not fail
them: RUSTSEC-2026-0192 (`ttf-parser` 0.25.1, unmaintained),
RUSTSEC-2024-0449 (`unsafe-libyaml` 0.2.11, unmaintained),
RUSTSEC-2026-0186 (`memmap2` 0.9.10, unsound), RUSTSEC-2026-0486
(`rustix` 1.1.4, unsound).

Evidence: `tools/gate.sh --require-backend` green, 454 passed, 1
ignored, 525 s. The harness executable took 408.60 s. The `audit`
step printed `age-days 0` for advisory database commit `3eebb903`
and read 324 crate dependencies with `cargo audit` 0.23.0.

Follow-up, same day: `cargo update -p memmap2 -p rustix@1.1.4`
moved `memmap2` to 0.9.12 and `rustix` to 1.1.6. RUSTSEC-2026-0186
and RUSTSEC-2026-0486 no longer appear, and two informational
advisories stay. `cargo tree -i` prints no host dependent for either
crate, so the macOS build graph did not change. Evidence:
`cargo clippy --offline --workspace -- -D warnings` green with no
recompile, and `cargo test --offline --workspace --no-run` green. No
full gate ran for this change.

Open: the Windows host needs `cargo-audit` and a fetched database,
and the default path of T24 rule 2 is not tested there. No case
holds the 90-day boundary. No separate phase review ran.

## Windows host status (2026-12-08)

Host: Windows 11 Pro 10.0.26300, Git Bash. subscript-typegpu at
`f389155`, yawgpu at `80e3c63`.

The backend gate library is yawgpu built with `--features tiled`.
The live library is yawgpu built with `--features vulkan,tiled`.
yawgpu has no Direct3D feature, so Vulkan is the Windows live backend.

Evidence:

- `tools/gate.sh --require-backend` on Noop: green, 513 passed,
  1 ignored, 780 s. The `audit` step used the default `ADVISORY_DB`
  value. It printed commit `3eebb903` and `age-days 9`, and read 324
  crate dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 322 s.
- `tools/window.sh examples/ui-demo/main.ts` on Vulkan at `c2fefd1`:
  exit 0, 2495 frames, no `FAIL`. The owner checked the window
  visually.

Closed: the T24 open item. The Windows host has `cargo-audit` and a
fetched database, and the gate passed with the default path of T24
rule 2.

Findings:

- `check_tiled_backend` in `tools/gate.sh` returns success when `nm`
  is not on `PATH`. Git Bash on this host has no `nm`, so the gate
  does not check the `tiled` exports on Windows.
- A gate run with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan` at `d9a7582` was
  red. `b22-first-program` printed `readback:counter=35` against the
  Noop golden `readback:counter=0`. The host line printed 35. The
  goldens record Noop output, so this is not a defect.

Open: Windows regeneration (`tools/regen.sh`) did not run. The gate
on Windows has no build-time row in `specs/tracking/build-time.md`
because Windows is not the reference machine.

### Re-run at `ee0a467` (2026-12-11)

subscript-typegpu at `ee0a467`, yawgpu at `3cea057`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 525 passed,
  1 ignored, 841 s. The `audit` step printed commit `6f2f9f0c` and
  `age-days 2`, and read 324 crate dependencies. `check_ios_toolchain`
  returns success on a host that is not Darwin.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 400 s. The test took 376.02 s against 291.34 s at
  `f389155`. The live test now also runs the ship function of each
  `x` program. `x40-live-backend-type` passed on Vulkan.

The findings and the open items above are unchanged.

### Re-run at `6a24d6c` (2026-12-12)

subscript-typegpu at `6a24d6c`, yawgpu at `e542064`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 532 passed,
  1 ignored, 731 s. The harness ran one test in a separate executable
  run (16.73 s) and 80 tests in the main run (452.58 s). The C
  forwarder `crates/harness/c/subscript_typegpu_forward.c` compiled
  on this host. The `audit` step printed commit `6f2f9f0c` and
  `age-days 3`, and read 324 crate dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 389 s.

The findings and the open items above are unchanged.

### Re-run at `ecba057` (2026-12-12)

subscript-typegpu at `ecba057`, yawgpu at `e542064`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 533 passed,
  1 ignored, 788 s. The harness ran one test in a separate executable
  run (18.48 s) and 81 tests in the main run (514.22 s). The `audit`
  step printed commit `6f2f9f0c` and `age-days 4`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 435 s. `x42-live-depth-compare` passed on Vulkan.

The findings and the open items above are unchanged.

### Re-run at `040213a` (2026-12-13)

subscript-typegpu at `040213a`, yawgpu at `e542064`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 534 passed,
  1 ignored, 793 s. The harness ran one test in a separate executable
  run (18.75 s) and 82 tests in the main run (522.46 s). The `audit`
  step printed commit `6f2f9f0c` and `age-days 4`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 446 s. `x43-live-depth-only` passed on Vulkan.

The findings and the open items above are unchanged.

### Re-run at `0e87238` (2026-12-14)

subscript-typegpu at `0e87238`, yawgpu at `0001940`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 535 passed,
  1 ignored, 834 s. The harness ran one test in a separate executable
  run (18.71 s) and 83 tests in the main run (523.01 s). The `audit`
  step printed commit `9af89d8d` and `age-days 2`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 443 s. `x44-live-depth-cube` passed on Vulkan.

The findings and the open items above are unchanged.

### Re-run at `a238eb8` (2026-12-18)

subscript-typegpu at `a238eb8`, yawgpu at `0001940`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 540 passed,
  1 ignored, 968 s. The harness ran one test in a separate executable
  run (19.21 s) and 88 tests in the main run (605.55 s). The `audit`
  step printed commit `9af89d8d` and `age-days 6`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 481 s. `x45-live-discard` passed on Vulkan.

The Windows gate wall time at `ecba057`, `040213a`, `0e87238`, and
`a238eb8` was 788 s, 793 s, 834 s, and 968 s. The harness main run
rose from 514.22 s to 605.55 s, and the third test executable rose from
145.00 s to 180.15 s. Windows is not the reference machine, so no
budget applies.

The findings and the open items above are unchanged.

### Re-run at `df59416` (2026-12-18)

subscript-typegpu at `df59416`, yawgpu at `0001940`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 540 passed,
  1 ignored, 991 s. The harness ran one test in a separate executable
  run (17.09 s) and 88 tests in the main run (640.22 s). The third
  test executable took 194.57 s. The `audit` step printed commit
  `9af89d8d` and `age-days 6`, and read 324 crate dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 534 s. The test took 527.68 s. `x46-live-depth-fragment`
  passed on Vulkan.

The findings and the open items above are unchanged.

### Re-run at `883f778` (2026-12-18)

subscript-typegpu at `883f778`, yawgpu at `0001940`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 541 passed,
  1 ignored, 887 s. The harness ran one test in a separate executable
  run (17.05 s) and 89 tests in the main run (575.29 s). The third
  test executable took 182.90 s. The `audit` step printed commit
  `9af89d8d` and `age-days 7`, and read 324 crate dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 478 s. The test took 472.41 s. `x47-live-derivatives`
  passed on Vulkan.

The gate took 104 s less than at `df59416`, with one more program.
The Windows wall time varies between runs by at least this amount.

The findings and the open items above are unchanged.

### Re-run at `68f9bd4` (2026-12-18)

subscript-typegpu at `68f9bd4`, yawgpu at `0001940`. The gate library
uses the same features as above. The live lane did not run, because
this change adds no `x` program.

- `tools/gate.sh --require-backend` on Noop: green, 541 passed,
  1 ignored, 1211 s. The harness ran one test in a separate
  executable run (20.48 s) and 89 tests in the main run (617.25 s).
  The third test executable took 448.84 s against 182.90 s at
  `883f778`. The `audit` step printed commit `9af89d8d` and
  `age-days 7`, and read 324 crate dependencies.

The findings and the open items above are unchanged.

### Re-run at `eb7ed8c` (2026-12-20)

subscript-typegpu at `eb7ed8c`, yawgpu at `365f350`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 541 passed,
  1 ignored, 1344 s. The harness ran one test in a separate
  executable run (19.45 s) and 89 tests in the main run (808.39 s).
  The third test executable took 284.76 s. The `audit` step printed
  commit `9af89d8d` and `age-days 8`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 881 s wall time, 870.52 s test time. The new
  `x48-live-texture-helper` passed inside the one live test.

The findings and the open items above are unchanged.

### Re-run at `067a9be` (2026-12-20)

subscript-typegpu at `067a9be`, yawgpu at `365f350`. The libraries
use the same features as above.

- `tools/gate.sh --require-backend` on Noop: green, 542 passed,
  1 ignored, 908 s. The harness ran one test in a separate
  executable run (18.31 s) and 90 tests in the main run (598.15 s).
  The third test executable took 175.00 s. The `audit` step printed
  commit `9af89d8d` and `age-days 9`, and read 324 crate
  dependencies.
- `tools/live.sh` with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`: green,
  1 passed, 475 s wall time, 461.65 s test time. The new
  `x49-live-sample-grad` passed inside the one live test.

The findings and the open items above are unchanged.
