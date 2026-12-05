# P30 — the range form of `writeBuffer`

## The request (2026-12-05, revision `4471e2e`)

A downstream renderer keeps one byte array for each record table. It
packs a changed record into that array with `Context.bytesInto` and
uploads only the changed range. `GPUQueue.writeBuffer` took the whole
array only. A five-argument call failed: "error[S100]: `writeBuffer`
expects 3 argument(s) (3 required), got 5". Each upload needed a new
array and a copy, or an upload of the whole table. A6 and J15 are the
contract.

## Evidence

Red, before the change: the differential test of b36 exited 101. The
dev child reported "error[S100]: `writeBuffer` expects 3 argument(s)
(3 required), got 5" at `b36-write-buffer-range.ts:33:19`.

The spelling of J15 rule 1, measured with `tools/regen.sh` at subscript
`b714788d`:

- `dataOffset?: u64, size?: u64` failed: "error[S012]: optional
  parameters imply `undefined`; use a default value or `T | null`".
- `dataOffset: u64 | null = null, size: u64 | null = null` failed:
  "error[S011]: unions are limited to `Ref | null`; `u64 | null` is
  not a reference type union", at `webgpu.ts:2443:17` and `:42`.
- A first default spelling recorded the omission in a field of the
  queue from inside the default expression. It kept state between
  calls, and J15 now forbids that.
- `dataOffset: u64 = 0, size: u64 = WRITE_BUFFER_WHOLE_SIZE`, with
  `const WRITE_BUFFER_WHOLE_SIZE: u64 = 0xFFFFFFFFFFFFFFFF`, checked.

The language request for an absent value-typed argument is in
`language-request.md`.

Green, before the review fixes: `tools/gate.sh --require-backend`
green, 544 s, 477 passed, 1 ignored (live). The previous row is 511 s
/ 476 (P29). The facade has 158 exports, and the EG4 snapshot reaches
all 158.

Green, after the review fixes: `tools/gate.sh --require-backend`
green, 559 s, 480 passed, 1 ignored (live). The three A6 generator
tests are the change in the count. `tools/live.sh` with
`SUBSCRIPT_TYPEGPU_BACKEND=metal` green, 236 s, 1 passed. x33 reads
the records back through a compute kernel on the device.

The A6 generator rejections, red with the checks removed: `cargo test
-p subscript-typegpu-webgpu-gen --offline --test main
write_buffer_range_red` exited 101. All three cases failed with
"invalid range policy unexpectedly generated".

## Phase review (2026-12-05)

A no-context reviewer read the change. Result: no CRITICAL, 1 MAJOR,
7 MINOR.

| Finding | Disposition |
| --- | --- |
| MAJOR 1: the A6 policy rejections of the generator had no fixture and no red. | Fixed: three generator tests, red recorded above. A6 "Tests" and the P30 exit name them. |
| MINOR 1: the scope test exempted b36 by file name. | Fixed: one scoped `writeBuffer` is a valid shape for every program. |
| MINOR 2: the coverage test printed the whole snapshot on a mismatch. | Fixed: the message is the previous one. |
| MINOR 3: b36 did not reach the J15 offset check or the A6 overflow check. | Fixed: b36 calls both, and the records stay unchanged. |
| MINOR 4: J15 cited checker diagnostics with no recorded run. | Fixed: the runs are in the evidence above. |
| MINOR 5: the language-request log holds an entry for another request. | Fixed: that log is a separate commit. |
| MINOR 6: the A6 declaration in the header had no comment. | Fixed: the generator emits one. |
| MINOR 7: the A6 row and the member name are literal in the generator. | Accepted: the row switches one export on, as S3 does, and the ledger rejects a dead row. |
