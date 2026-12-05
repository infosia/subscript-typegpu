# Block: API layer (J-rules)

P0 contract. Rev 0, 2026-08-22. Rev 1 (the host-owned device caches its
queue, `GPUDeviceCreation`), 2026-10-30. Rev 2 (J15: the range form of
`writeBuffer`), 2026-12-05. Rev 3 (J15 Rev 1: optional parameters),
2026-12-05. These rules come from the proof of
concept at <https://github.com/infosia/subscript-gpu>, restated as
first-party rules. The API generator, the `[api]` policy section, and
`lib/webgpu.ts` cite them by id.

## 1. Lifetime

- **J7 — Disposal replaces collection.** The API layer has no garbage
  collection. Every owned wrapper declares `dispose()` and
  `[Symbol.dispose]()`. An IDL `destroy()` method stays a separate
  method where the IDL has one. The facade C surface keeps its
  release names.

## 2. Coverage

- **J9 — The deviation catalogue.** Every IDL member of the covered
  subset is exactly one of three things: generated, deviation-rowed
  with a reason and the deviating shape, or excluded with a reason.
  The generator enforces the trichotomy. An unpoliced IDL member is a
  generation error. The check runs two-way per F18.

## 3. The host seam

- **J13 — The host handoff seam.** A generated API class takes its
  facade handles through a public constructor. The class holds those
  handles in public fields. A host wraps engine-owned handles through
  this seam. The seam is policy-required and fail-loud. (The proof
  of concept numbered this rule H15. H2, H3, and H5 are adapter rules
  in `facade-generator.md`, so the number moved.)

## 4. Attributes

- **J14 — An IDL attribute generates as a read accessor.** Rev 0,
  2026-08-25. subscript R37 gives a class a read accessor, so the
  API layer spells an IDL attribute the way the WebGPU JavaScript
  API spells it. A program writes `buffer.size`, `texture.format`,
  and `device.queue`. The generator emits `get name(): T { ... }`
  from the attribute plan, and the body is the body it emits today.

  The `attribute-method` pattern and its 14 deviation rows leave the
  policy. A faithful attribute is a generated member under J9, so it
  carries an `[[api.generate]]` row and no deviation row. The
  generator rejects the retired pattern name, so a stale row fails
  loudly.

  `GPUHostOwnedDevice` is a policy class, not an IDL class. Rev 1,
  2026-10-30 (P17, owner choice Q1): `GPUHostOwnedDevice.create`
  acquires one queue reference and caches it, so `queue` is a read
  accessor on both device classes, and a read never allocates.
  `GPUHostOwnedDevice.dispose()` (and `[Symbol.dispose]`) releases
  only that queue reference, never the device, which the host owns.
  Both device classes declare `implements GPUDeviceCreation`, a
  policy interface (subscript §208) with no IDL counterpart. Its
  members are the methods that both classes emit with the same
  signature (the creation methods and `hasFeature`) and the `queue`
  read accessor. `popErrorScope`,
  `destroy`, and `dispose` are not members, because their shapes
  differ. Its existing `host-owned-wrapper` row states the shape.

  A write accessor does not appear. Every covered IDL attribute
  except `label` is read-only, and `label` keeps its write-only
  method. The facade exposes no label getter, and subscript R37
  rejects a write accessor that has no read accessor beside it, so
  no accessor pair is possible. The `label-method` rows state that
  cause.

## 5. What is not a rule here

The proof of concept ran the API layer as slices named E1 through E8.
Those names are schedule labels. E1, E4, and E6 mean the encoder-area
rules of `facade-generator.md` in this repository. A test file that
carried a slice name carries an area name instead:
`api_encoders_red`, `api_device_events_red`,
`api_capability_queries_red`, `api_device_descriptor_red`.

Q32, Q33, R11, R16, R19, and every other Q- or R-id name a subscript
language feature or a subscript change request. They resolve in the
subscript repository.

## 5. Queue writes

- **J15 — `writeBuffer` takes an optional source range.** Rev 0,
  2026-12-05. Rev 1, 2026-12-05: subscript §406 accepts an optional
  parameter of a value type. Rev 1 removes the sentinel `<whole>` of
  Rev 0 and its named constant. The WebGPU method is
  `writeBuffer(buffer, bufferOffset, data, dataOffset?, size?)`. For a
  byte array, `dataOffset` and `size` count bytes.
  1. The API method is
     `writeBuffer(buffer: GPUBuffer, bufferOffset: u64, data: u8[], dataOffset?: u64, size?: u64): boolean`.
     The body tests presence with `== undefined` or `!= undefined`
     (§406 rule 3). `lib/webgpu.ts` declares no sentinel constant for
     this method. The method keeps no state between calls.
  2. If `dataOffset` and `size` are both absent, the method calls the
     whole-array export and returns `true`. The bytes that reach the
     backend do not change.
  3. Otherwise, an absent `dataOffset` is 0. A call cannot pass
     `size` without `dataOffset`, because §406 rejects an `undefined`
     argument. If `dataOffset` exceeds
     `data.length`, the method returns `false` and calls nothing. An
     absent `size` is `data.length - dataOffset`. Each passed value,
     the largest `u64` included, goes to the A6 export unchanged. The
     method returns whether the status is 1.
  4. The method makes no copy of `data`.
  5. The deviation row of `GPUQueue.writeBuffer` states the
     differences from JavaScript. JavaScript throws an
     `OperationError` for a range outside `data`, and this method
     returns `false` and writes nothing. JavaScript returns
     `undefined`, and this method returns a `boolean`.
  Tests: `programs/b36-write-buffer-range.ts` runs headless under dev
  and ship. A storage buffer holds three 16-byte records, each
  `(9, 9, 9, 9)`. A byte array holds `(1, 2, 3, 4)`, `(5, 6, 7, 8)`,
  and `(10, 11, 12, 13)`. After `writeBuffer(buffer, 16, bytes, 16, 32)`,
  a copy readback prints `(9, 9, 9, 9)`, `(5, 6, 7, 8)`,
  `(10, 11, 12, 13)`. The program also prints the result of a
  four-argument call, of a range outside the array (`false`, buffer
  unchanged), and of a range outside the buffer (the validation error
  of an error scope). Rev 1 adds two calls. A `size` of the largest
  `u64` with a `dataOffset` of 16 prints `false`, and the readback
  after it shows no change. A `size` of 0 prints `true`. Red at Rev 0:
  the first call prints `true` and writes the rest of the array.
  `programs/x33-live-write-buffer-range.ts` runs
  the first case on a device and reads the records back through a
  compute kernel.
