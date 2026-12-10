# P44 — the backend type of an adapter

Rule: `api-layer.md` J21. Pins: subscript `48ec01ea`.

## Red

`subscript-typegpu-harness dev programs/b43-backend-type.ts` against
the P43 API layer failed the checker:

```text
error[S018]: `GPUAdapterInfo` has no member `backendType`
```

## Values

| Host | Backend | Tier | `backendType` |
| --- | --- | --- | --- |
| Gate library, `SUBSCRIPT_TYPEGPU_BACKEND` unset | Noop | dev, ship | `null` (b43 golden) |
| Apple M2, yawgpu `metal,tiled` | Metal | dev, ship | `metal` |
| Android phone, Adreno 740, yawgpu for `aarch64-linux-android` | Vulkan | ship | `vulkan` |
| The same phone, `SUBSCRIPT_TYPEGPU_BACKEND` unset | Noop | ship | `null` |

The Android run used the T30 functions. `emit_ship_sources_in` wrote
the C of b43 and x40 with `ShipEntry::Main`, and
`ship_link_inputs_for("aarch64-linux-android")` built the archives.
NDK 30 clang (`aarch64-linux-android33`) linked them with `-ldl -llog
-lunwind -lm -lc`. The phone ran the program from `/data/local/tmp`
with `SUBSCRIPT_TYPEGPU_BACKEND=vulkan`. x40 printed `PASS`. The dev
tier does not run on Android.

## Gate

Run 1: `tools/gate.sh --require-backend` green, 784 s, 524 passed,
1 ignored. The phase review then found two MAJOR findings.

Run 2, after the fixes: green, 778 s, 528 passed, 1 ignored (live).
The backend library is yawgpu `3cea057` built with `metal,tiled`. The
previous row is 888 s (P43).

## Live

`tools/live.sh` on Metal green, 442 s. x40 printed `PASS`.

## Phase review

A no-context Opus review found no CRITICAL finding.

| Severity | Finding | Resolution |
| --- | --- | --- |
| MAJOR | Four generator rejection paths have no red case | Four cases in `api_capability_queries_red.rs` |
| MAJOR | J21 does not state the Noop value | Rule 3 states `"null"` |
| MINOR | Two policy reasons in `lib/webgpu.ts` name internal layers | Rewritten for a script author |
| MINOR | The extension accounting applies to some synthetic enums only | A doc comment states the scope |
| MINOR | Tracking sections pending | Filled |
