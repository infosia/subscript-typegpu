# Block: kernel (K-rules)

P2 contract. Rev 0, 2026-08-22. Rev 1 (K9, K14, K15, K17),
2026-08-22. Rev 2 (K18–K24), 2026-08-23. Rev 3 (K18, K19, K22),
2026-08-23. Rev 4 (K14 shadowing), 2026-08-23. Rev 5 (K10, K25–K28),
2026-08-23. Rev 6 (K25 Rev 1 argument order, K27 count), 2026-08-23. Rev 7
(K29–K31 WGSL shells), 2026-08-23. Rev 8 (K14 Rev 5 one order),
2026-08-23. Rev 9 (K19 Rev 4 FixedArray constants), 2026-08-24. Rev 10 (K14
Rev 6 literal suffixes), 2026-08-24. Rev 11 (K14 Rev 6 logic
parentheses), 2026-08-24. Rev 12 (K5 Rev 1 `using`, absence test),
2026-08-30. Rev 13 (K14 Rev 7 bitwise parentheses), 2026-09-01. Rev 14 (K14 Rev 8 bitwise pairs), 2026-09-01. Rev 15 (K7 `throw` and `try`, K14 Rev 9 source names), 2026-09-29. Rev 16 (K7 updates and
assignments used as values, `let x: T;`), 2026-10-05. Rev 17 (K7 `for` step shape, generator
`for...of`), 2026-10-11. Rev 18 (K7 `do…while`, K9 sequence
expressions), 2026-10-30. Rev 19 (K7 the loop-form step, K9 Rev 2
schema construction), 2026-10-30. Rev 20 (P17 slice 2: K7 Rev 20,
K11 Rev 1, K32, K33), 2026-10-30. Rev 21 (P17 review: K18 Rev 1,
K11 Rev 1 one argument and the domain, K33 `self_`), 2026-10-30. Rev 22 (K1 Rev 1 fewer
parameters), 2026-11-09. Rev 23 (K14 Rev 10 the struct closure,
K34, K35), 2026-11-28. Rev 24 (K8 Rev 1 written parameters),
2026-11-28. Rev 25 (K36 matrix columns), 2026-11-28. Rev 26 (K37 binding
parameters), 2026-12-11. Rev 27 (K38, K39 fragment `discard`),
2026-12-18. Rev 28 (K40, K41 derivative builtins), 2026-12-18. Rev 29
(K11 Rev 2 more `Math` members), 2026-12-18. Rev 30 (K37 Rev 1
texture and sampler binding parameters), 2026-12-19. Plan §3 D2, D3, D7, D9 and §4
govern this block. The pipeline declaration, the layout classes,
and the binding wrappers are `pipeline.md` (PI-rules). Schemas are
`schema.md`.

## What a kernel is

- **K1 — A kernel is a module-level function.** It has a name, no
  `export` requirement, no decorator, no directive. The generator
  finds it through a pipeline declaration (PI1). Its signature is
  `(res: L, ctx: ComputeInvocation): void` for one bind group, or
  the two-, three-, and four-layout forms PI2 names. It is not
  `async`, not a generator, and returns `void`.
  Rev 1, 2026-11-09 (owner decision: the shape may change): a kernel,
  a vertex entry, and a fragment entry can declare fewer parameters
  than the pipeline form. subscript §243 rule 2 accepts the function
  at the function-type place, and the checker records an adapter
  lambda with no environment that calls it. The generator reads the
  adapter as the named function. Each absent trailing parameter takes
  its type from the pipeline form, and the body cannot read it. An
  absent layout parameter takes its class from the type argument of
  the declaration, and its bindings stay in the emitted layout. An
  absent invocation parameter emits no builtin that the body does not
  read. A lambda literal stays a K1 diagnostic.
- **K2 — The call graph is the GPU code.** Every function the kernel
  calls, directly or through a helper, is GPU code and obeys this
  block. The graph is acyclic. A cycle is a diagnostic that names
  the cycle. A helper is a module-level function with value-type
  parameters and a value-type or `void` return. A helper never takes
  a layout class or `ComputeInvocation`.
- **K3 — Everything else is host code.** A function the kernel does
  not reach is never inspected. Host code and GPU code live in one
  file.

## Types in a kernel

- **K4 — Value types only.** A kernel local, parameter, or return
  is `f32`, `i32`, `u32`, `boolean`, a library vector or matrix, a
  schema class, or a `FixedArray` of those. `f16` is storage-only
  (LY11 spirit): a kernel reads and writes an `f16` field through an
  `f32` conversion only when a later revision admits it. No revision
  admits it yet: an `f16` field access in a kernel is a diagnostic,
  and the `vec2h`, `vec3h`, and `vec4h` factories are host code.
- **K5 — Rejected types.** `string`, `T[]`, `Map`, `Set`, a reference
  class, `Nullable`, a function value, `f64`, `i64`, `u64`, `i8`,
  `u8`, `i16`, `u16`, `Date`, `RegExp`, `object`, a `Worker`. Each is
  a diagnostic that names the construct and this rule. Rev 1: a
  `using` declaration in a kernel body (the HIR `Stmt::Let` with
  `dispose` true) is a K5 rejection with a fixture. The HIR
  `ExprKind::AbsenceTest` is a K5 rejection in the emitter without a
  fixture: the checker emits the node only for a descriptor member,
  and it rejects `undefined` on a kernel local first (`S012`, measured
  2026-08-30).
- **K6 — Literals are typed by context.** The HIR types every
  literal (subscript R26). The emitter writes the WGSL suffix from
  `Expr.ty`: `1u`, `1i`, `1.0f`. A `boolean` literal is `true` or
  `false`.

## Statements

- **K7 — The statement set.** `let`, `const`, expression statement,
  assignment (including `+=` and family), `if`/`else`, `for` with an
  initializer, a condition, and a step, `while`, `return`. P4 adds
  `switch`, `break`, `continue`. A `for...of` over a `FixedArray` is
  emitted as an index loop. Any other statement is a diagnostic.
  `throw` and `try` (subscript §115) are diagnostics under this rule.
  An assignment, a compound assignment, and an increment or a
  decrement (`x++`, `++x`, `x--`, `--x`, subscript §150) are legal
  only as an expression statement, a `for` initializer, or a `for`
  step. An update emits as a compound assignment, for example
  `i += 1u` for a `u32` `i++`, because WGSL has no increment
  expression. An assignment or an
  update whose value the kernel reads, for example `a[i++] = v`, is a
  diagnostic under this rule. A `let x: T;` without an initializer
  (subscript §158) emits a WGSL `var x: T;`.
  A `for` step is one expression statement or empty. A step that the
  subscript lowering expands to several statements, for example
  `res.out[k + 0]++`, is a diagnostic under this rule. A `for...of`
  over a generator (subscript §176) is a diagnostic under this rule.
  Rev 19, 2026-10-30: when a `for` loop emits as a WGSL `loop`
  (its condition or step has a prelude), the step emits in the
  `continuing` block, so `continue` runs the step as it does on the
  host. Rev 20, 2026-10-30 (P17): a `do…while` (subscript §203)
  emits as `loop { <body> continuing { <condition prelude> break if
  !(<condition>); } }`, so `continue` reaches the test as it does on
  the host. The uniformity analysis treats it as a `while`. A logical
  assignment `p &&= v` or `p ||= v` (subscript §199) on a `bool`
  local or field in statement position emits as `if (p) { p = v; }`
  or `if (!p) { p = v; }`. A logical assignment used as a value stays
  a diagnostic under this rule.
- **K8 — `let` and `const` map to `var` and `let`.** A subscript
  `const` binding emits a WGSL `let`. A subscript `let` binding emits
  a WGSL `var`. A value class local is always `var`, because the
  kernel assigns its fields.
  Rev 1, 2026-11-28: a parameter that the body writes becomes a
  `var`. A WGSL parameter is immutable *(docs)*. A write is an
  assignment, an update, or a write to a field or an element of the
  parameter. The WGSL function declares a written parameter as
  `_g_parameter_<name>`. It starts with `var <name> =
  _g_parameter_<name>;` for each one, in parameter order. `<name>`
  is the K14 name, and a generated name that is not free gets a `_`
  suffix. A parameter that the body only reads keeps its name and
  gets no `var`. The caller's value does not change (K13). The rule
  covers a helper, an instance of a generic helper, a method of a
  `@ValueType` class, a local function, and the value inputs of a
  render entry. A write to the receiver of a method stays the K33
  diagnostic. A write to an invocation builtin (a field of
  `ComputeInvocation`, `VertexInvocation`, or `FragmentInvocation`)
  is a K8 diagnostic, because a WGSL builtin input is immutable.
  subscript rejects a local function that writes a parameter of its
  enclosing function (S100). Measured at
  `ef54ad6`: `function bump(x: u32, v: Vec2f)` with `x = x + 1;`
  and `v.x = 2.0;` emitted `x = x + 1u;` and `v.x = 2.0f;` with no
  diagnostic.

## Expressions

- **K9 — The expression set.** Rev 1, 2026-08-25 (the factory root,
  EG11). Literals, locals, parameters, field access, `FixedArray`
  index, binding access (PI6), unary `-`, `!`,
  `~`, binary `+ - * / %`, comparisons, `&&`, `||`, `&`, `|`, the
  conditional `?:` (lowered to `if`/`else` over a `var` placed
  where the expression is evaluated — inside the loop for a loop
  condition, inside the chosen branch for a nested conditional — so
  both sides keep short-circuit evaluation), `as` casts among `f32`,
  `i32`, `u32`, calls to
  helpers, calls to library methods (K10), `new` of a library
  vector or matrix, `new` of a schema class with all fields set by
  its constructor (Rev 2, 2026-10-30: the constructor body is one
  `this.<field> = <parameter>` per field and nothing else, in any
  order, or the parameter-property form, and the emitter passes the
  arguments in field order; any other constructor body is a
  diagnostic that names the class), and the `vec3f` family of factories. Any other
  expression is a diagnostic: a template string, an array literal,
  a lambda, `await`, `yield`, a `Math` call outside K11, a
  `JSON`/`Date`/`RegExp` call, `Length` of a `T[]`, and a sequence
  expression (subscript §201 lowers a `push` of several values to
  one).
- **K10 — Library methods map to WGSL.** Rev 1. The generator
  carries one table from (receiver type, method) to an emission:
  `Vec*f.add` → `a + b`, `sub` → `-`, `mul` → `*` (componentwise),
  `scale` → `v * s`, `dot` → `dot(a, b)`, `cross` → `cross(a, b)`,
  `length` → `length(a)`, `normalize` → `normalize(a)`, `Mat*.mul` →
  `a * b`, `mulVec` → `m * v`, `transpose` → `transpose(m)`. Integer
  vectors map the same operators. K25, K26, and K27 add rows. The
  table is the one place a method gets GPU meaning. A method outside
  the table is a diagnostic. A generator test reads the method set
  of every vector, matrix, and atomic class in `lib/typegpu-types.ts`
  from the HIR and asserts that the table has a row for each method
  and no row for a method that does not exist.

- **K11 — Scalar builtins.** `Math.abs`, `min`, `max`, `floor`,
  `ceil`, `sqrt`, `pow`, `exp`, `log`, `sin`, `cos`, `tan`, `fround`
  map to the WGSL builtin of the same name (`fround` to nothing: the
  value is already `f32`). Library free functions `clamp`, `mix`,
  `step`, `smoothstep`, `fract`, `sign` in `typegpu-types.ts` have
  real bodies and map to their WGSL names. Any other `Math` member
  is a diagnostic. Rev 1, 2026-10-30 (P17, owner choice): the `Math`
  members take `f64` arguments, so a kernel writes the cast form
  `Math.max(a as f64, b as f64) as f32`. The emitter accepts an
  `<f32 expression> as f64` argument and an `as f32` result around a
  K11 call, drops both casts, and emits the builtin on `f32`.
  `Math.max` and `Math.min` with three or more arguments (subscript
  §201) emit as nested two-argument calls. `Math.max()` and
  `Math.min()` with no argument are a diagnostic. An `f64` value
  anywhere else stays a K12 diagnostic. `isNaN`, `isFinite`,
  `Number.isNaN`, and `Number.isFinite` are a diagnostic that says
  NaN and infinity tests are not portable in WGSL, because WGSL lets
  an implementation assume that NaN and infinities are absent
  *(docs)*. `Math.max(x)` and `Math.min(x)` with one argument emit
  `x`. A non-finite float literal is a diagnostic that names it. The
  builtins keep their WGSL domain: outside it (for example `pow` with
  a negative base) WGSL gives an undefined result where the host
  gives the JavaScript value, so the GPU and `simulateCompute` can
  differ *(docs)*.
  Rev 2, 2026-12-18. Source: a request of 2026-12-18 from a downstream
  renderer. Measured by the requester at `31d7448`:
  `Math.log2(scaled as f64) as f32` gives "K12: cast is not among
  f32, i32, and u32", which names the cast and not the member.
  1. These `Math` members join the table and map to the WGSL builtin
     of the same name: `log2`, `trunc`, `sign`, `atan2`, `asin`,
     `acos`, `atan`, `asinh`, `acosh`, `atanh`, `sinh`, `cosh`, and
     `tanh`. They take the Rev 1 cast form. `Math.atan2(y, x)` keeps
     the argument order of WGSL `atan2(y, x)`. `Math.sign(-0)` is
     `-0` on the host, and WGSL `sign(-0.0)` is `0.0` *(docs)*. The
     two values compare equal.
  2. `Math.round` stays outside the table. JavaScript rounds a half
     toward positive infinity, and WGSL `round` rounds a half to the
     even value *(docs)*, so `Math.round(2.5)` is 3 on the host and 2
     on the GPU *(docs)*. JavaScript has no `Math.exp2`. `Math.log10`,
     `log1p`, `expm1`, `cbrt`, `hypot`, `random`, `clz32`, `imul`,
     and the bit conversions have no WGSL builtin of the same meaning.
  3. A `Math` member outside the table is a K11 diagnostic with the
     message "`Math.<member>` has no WGSL form". The cast form does
     not hide it: the generator checks the member before the K12 cast
     check, so `Math.log10(x as f64) as f32` gives the K11 diagnostic.
  4. `b52-math-builtins` runs one compute kernel that calls each
     member of rule 1 on fixed `f32` inputs inside the domain of each
     builtin. The WGSL golden shows each builtin, and `naga`
     validates it. The program prints one `host:` line from
     `simulateCompute`. A reject fixture
     `k11-math-member-cast.ts` holds `Math.log10(x as f64) as f32` and
     shows the rule 3 diagnostic. Red: before the change, it gives the
     K12 cast diagnostic.
- **K12 — Casts.** `x as f32`, `x as i32`, `x as u32` emit `f32(x)`,
  `i32(x)`, `u32(x)`. A cast to or from any other type is a
  diagnostic, except the K11 cast form, the K32 enum cast, and the
  round trip `x as f64 as f32` on an `f32` value, which emits `x`
  (subscript lowers a one-argument `Math.max` or `Math.min` to its
  argument, so the K11 cast form of that call reaches the emitter as
  this round trip).
- **K13 — Value semantics are preserved.** A schema or vector local
  assigned from a binding or another local copies, in WGSL as in
  subscript. The emitter never synthesizes a pointer in P2. A helper
  receives arguments by value and returns by value.

## Emission

- **K14 — The emitted WGSL is deterministic.** Rev 8. Declaration
  order, the same for every module: `enable` directives, the raw
  declarations text (K30) when the program has one, the schema
  structs the module references in first-use order, shells (K29) in
  declaration order, binding declarations in group and binding
  order, module constants and private and workgroup variables in
  declaration order, helpers in dependency order, the entry
  function. Rev 9: WGSL names are source names. Two program
  declarations that share one source name in one WGSL module are a
  diagnostic, because subscript §125 gives each module its own
  top-level names. Two classes in the checked program that share one
  source name, where at least one is a `@ValueType` class, are the
  same diagnostic, because WGSL struct names and layout constant
  names are source names. Two classes that share one source name,
  where the generator uses one as a layout and the other as a layout,
  a schema, or a varyings class, are the same diagnostic, because
  support-module exports are named by source name. Callees with no dependency between them are emitted
  in source-name order. Rev 4 and earlier placed module variables before the
  bindings. Rev 5 moved them after, so one order serves a module
  with and without shells, and every `.wgsl` golden was regenerated
  under it. Every emitted integer literal carries its
  WGSL suffix, `u` for `u32` and `i` for `i32` (Rev 6): an
  unsuffixed literal concretizes as an abstract `i32`, `naga`
  accepted `2147483648` in a `u32` context and Tint refused it with
  `value cannot be represented as 'i32'` (measured 2026-08-24, the
  atomic fluid example on Metal and recorded in
  `specs/tracking/p10-examples.md`). The emitter spells `i32`
  minimum as `(-2147483647i - 1i)`, because WGSL reads
  `-2147483648i` as negation of a literal above the maximum, `naga`
  accepted it, and Tint refused it (the same example, the second
  measurement). The emitter parenthesizes every mixed `&&` and
  `||` chain, because Tint requires the parentheses and `naga` does
  not (`mixing '&&' and '||' requires parenthesis`, the slime-mold
  tie condition, the third measurement). The emitter also
  parenthesizes a bitwise operand that mixes with an arithmetic or
  a comparison operator in one chain (`mixing '&' and '-' requires
  parenthesis`, the bitonic-sort measurement), and an operand that
  mixes two different bitwise operators, because the WGSL grammar
  gives them no relative precedence *(docs)*. Identifiers keep
  their subscript names. A name that collides with a WGSL reserved
  word or a builtin function or type gets a `_` suffix, through one
  function applied to every identifier the emitter writes: struct
  names, field names, bindings, locals, helpers, the entry, and the
  `_ENTRY` constant. The list of reserved words and builtins is
  committed in `mapping.rs`, and a test compares it with naga's
  lists. A mangled name that collides with an author identifier gets
  a further `_`. Rev 4, 2026-08-23: the emitter fixes the
  module-scope name set before it emits a body — struct names,
  binding names, module constants, private and workgroup variables,
  helpers, the entry — and a kernel local, a `for` variable, or a
  block-scoped local whose emitted name is in that set gets a `_`
  suffix, repeated until the name is free, on its declaration and
  every reference. A binding read never resolves to a local. Parentheses appear where precedence needs them,
  and the need is judged on the emitted WGSL operator, not on the
  subscript expression kind: a K10 method that lowers to an
  operator, a `Math.fround` that lowers to its argument, and a
  lowered `?:` are operands like any other.
  Whitespace is fixed: two-space indentation, one statement per
  line, no trailing space. A struct declaration carries no trailing
  semicolon.
- **K15 — Every emitted module validates.** Rev 1, 2026-08-22.
  `naga` is a dev-dependency (CLAUDE.md "Build time" rule 4), so the
  generator does not run it. The generator runs its own structural
  checks before it returns: every referenced name is declared, every
  binding has a unique group and binding pair, and every statement
  and expression is in the K7 and K9 sets. The harness validates
  every emitted module with `naga` on every test run (LY15, PI10).
  A naga failure there is a generator defect: the test names the
  generator as the owner and quotes naga's cause chain, because the
  author's program passed the checker and the generator's checks.
- **K16 — The WGSL golden.** For program `<stem>.ts` and pipeline
  declaration `<name>`, the module text is committed as
  `programs/<stem>.<name>.wgsl`. The harness compares the
  generator's text with the file byte for byte (T6). A program's
  golden output prints the module's line count by name, never the
  text. Rev 1, 2026-12-04: a declaration in an application module with
  the key `K` has the golden `programs/K.<name>.wgsl` (`library.md`
  LB6 rule 9).

## P4 — kernel depth (Rev 2, 2026-08-23)

- **K18 — More statements.** `switch` over an integer with a
  required `default`, `break`, `continue`, and a nested block join
  K7. A `switch` case body ends with `break`, `continue`, or
  `return`, or is empty and shares the next case's body, `default`
  included: the emitter writes `case a, b:` or `case a, default:`.
  A case body that falls through with statements is a diagnostic.
  Rev 1, 2026-10-30 (P17 review): two case selectors with one value
  (two literals, or two enum members with one value) are a
  diagnostic that names the value, because WGSL rejects a repeated
  selector. An empty last case emits an empty body.
  `break` and `continue` inside a `for`, `while`, or `switch` emit
  the WGSL statement of the same name. A `continue` inside a
  `switch` inside a loop targets the loop, as in WGSL.
- **K19 — Module constants.** Rev 5, 2026-08-29. A module-level
  `const` of a scalar, a library vector, or a library matrix type
  reaches a kernel as a WGSL `const` of the same name when the
  generator folds its initializer: a literal, a unary or binary
  expression of literals and other module constants, or a vector
  factory of such. The fold uses checked arithmetic in the
  constant's type. A division by zero, an overflow, any other
  initializer, and a mutable global are K19 diagnostics when a
  kernel reads the constant. A rejected `privateVar` initializer is
  a K20 diagnostic. Rev 5: a cycle between module constants is not a
  K19 case. subscript rejects a module initializer that reads a
  binding declared after it (`compiler.md` §67.1 rule 4c, from pin
  `f43e3b2`), and every cycle contains one such read. `tsc` rejects
  the same shape as TS2448. The generator therefore never folds a
  cycle, and it keeps no fixture for one. Rev 4: a module-level `const` of a `FixedArray` of a
  foldable scalar type reaches a kernel as a WGSL `const` array of
  the same name when every element folds under the same rules. The
  noise module's permutation tables are the first use.
- **K20 — Private and workgroup variables.** Rev 1, 2026-08-25 (the
  access forms, EG11). A module-level `const` whose initializer is
  `privateVar<T>(init)`, `workgroupVar<T>()`,
  or `workgroupArray<T>(n)` (library generic functions with real
  bodies over a `T` or a `T[]`, `n` a literal) declares a variable
  the kernel reaches by name. The emitter writes `var<private> x: T
  = init;`, `var<workgroup> x: T;`, or `var<workgroup> x: array<T,
  n>;`. `T` is a scalar, a library vector or matrix, or a schema
  class. Access is `x.$` and `x.$ = v` for a scalar variable, `x[i]`
  and `x[i] = v` for an array, and `x.length()`, as the binding
  wrappers (PI6 and EG11). Rev 2, 2026-08-25: the scalar forms are
  accessors on subscript R37. The accessor is named `$`, so a read
  records as the method `$`, and a write records as the method `$=`. A private or
  workgroup variable initialized with a value in WGSL's forbidden
  positions (a workgroup variable with an initializer) is a
  diagnostic.
- **K21 — Atomics.** `AtomicU32` and `AtomicI32` are library value
  classes (`@ValueType`, one field, size 4, align 4) legal as a schema
  field and as a workgroup variable type. Their methods `load()`,
  `store(v)`, `add(v)`, `sub(v)`, `min(v)`, `max(v)`, `exchange(v)`
  (each returning the old value where WGSL does) have real host
  bodies and emit `atomicLoad(&p)`, `atomicStore(&p, v)`,
  `atomicAdd(&p, v)` and family, where `p` is the emitted place of
  the receiver. The receiver must be a place inside a storage
  binding or a workgroup variable. A schema that holds an atomic
  cannot be copied to a local or written as a whole: both are
  diagnostics.
- **K22 — Barriers.** Rev 1, 2026-08-23. `workgroupBarrier()` and
  `storageBarrier()` are library free functions with empty host
  bodies, legal only as a statement in the kernel body, never in a
  helper. The generator enforces uniform placement itself, because
  `naga` did not reject a barrier after a non-uniform early return
  (measured 2026-08-23, `x08`). Both backends reject such a module
  at shader-module creation — Tint: "'workgroupBarrier' must only be
  called from uniform control flow" — and a program without an
  error scope then reads zeros from an invalid pipeline (corrected
  2026-08-23, plan §10 C4). The rule: a
  barrier statement is legal at the kernel body's top level, or
  inside `while`, `for`, and `if` statements whose conditions are
  uniform. A uniform expression reads only literals, module
  constants, `Uniform<T>` bindings, `length()` of a binding, and
  locals that were assigned only uniform expressions under uniform
  control. A builtin, a storage binding read, a workgroup or private
  variable read, and a helper result are non-uniform. A local
  assigned under a non-uniform condition is non-uniform from then
  on, and a `break` or `continue` under a non-uniform condition
  makes every local the loop writes non-uniform. A `for` step runs
  under the loop's condition. No `return` statement precedes a
  barrier in source order. No `break` or `continue` under a
  non-uniform condition leaves a loop that contains a barrier. A
  violation is a K22 diagnostic that names the statement and the
  non-uniform value. The analysis is conservative: it rejects some
  uniform programs and accepts no non-uniform barrier. The harness
  still runs naga. The idiom for a bounds check before a barrier is
  a conditional load: `partials[local] = global < n ?
  input[global].value : 0.0;`.
- **K23 — The workgroup builtins.** `ComputeInvocation.localId`,
  `workgroupId`, `numWorkgroups`, and `localIndex` emit their
  `@builtin` parameters when read (PI4).
- **K24 — The P4 rejections.** A `switch` with no `default`, a
  fallthrough with statements, a mutable global read in a kernel, a
  workgroup variable with an initializer, an atomic schema copied to
  a local, a barrier in a helper, an atomic method on a local, a
  `return` before a barrier, a barrier inside an `if` on a builtin,
  a barrier inside a loop whose condition reads a binding. Each with
  a fixture and one diagnostic.

## Vector builtins (P8)

- **K25 — Componentwise builtins.** Rev 1. `Vec2f`, `Vec3f`, and
  `Vec4f` gain the methods `abs()`, `floor()`, `ceil()`, `fract()`,
  `sqrt()`, `exp()`, `log()`, `sin()`, `cos()`, `tan()`, `sign()`,
  `min(other)`, `max(other)`, `clamp(low, high)`, `pow(other)`,
  `mix(other, amount: f32)`, `step(edge)`, `smoothstep(low, high)`,
  `distance(other): f32`, `reflect(normal)`, `refract(normal, eta:
  f32)`, and `faceForward(incident, reference)`. `Vec*i` gain
  `abs()`, `min(other)`, `max(other)`, and `clamp(low, high)`.
  `Vec*u` gain `min(other)`, `max(other)`, and `clamp(low, high)`.
  Each maps to the WGSL builtin of the same name. The receiver is
  the builtin's value argument, so the argument order follows the
  WGSL signature: `v.step(edge)` → `step(edge, v)`,
  `v.smoothstep(low, high)` → `smoothstep(low, high, v)`,
  `v.mix(other, a)` → `mix(v, other, a)`, `v.clamp(low, high)` →
  `clamp(v, low, high)`, `v.refract(n, eta)` → `refract(v, n, eta)`,
  `v.faceForward(i, r)` → `faceForward(v, i, r)`, and the rest with
  the receiver first. Each has a real host body over the scalar
  operation, so the CPU lane runs it. The host bodies use `Math`
  members from K11 and the scalar free functions, never a second
  formula. `Vec*i.abs()` of `i32` minimum is outside the domain: the
  host returns a value the `i32` cannot hold, WGSL returns the
  minimum. A gate program prints `step`, `smoothstep`, `mix`,
  `clamp`, `refract`, `faceForward`, and `select` on inputs whose
  result differs for every argument order, and the phase tracking
  records one hand check of those golden values against the WGSL
  specification.
- **K26 — Comparisons, bool vectors, `select`.** `lib/typegpu-types.ts`
  adds `Vec2b`, `Vec3b`, and `Vec4b` with `boolean` fields `x`, `y`,
  `z`, `w`, the methods `any(): boolean`, `all(): boolean`, and
  `not()`. They are value classes, not schemas: a `Vec*b` field in a
  `@ValueType` class is an SC5 diagnostic, because WGSL gives `bool`
  no host-shareable layout. Every float and integer vector gains
  `lt(other)`, `le(other)`, `gt(other)`, `ge(other)`, `eq(other)`,
  and `ne(other)`, each returning the `Vec*b` of the same width,
  and `select(other, mask: Vec*b)`, which takes this vector where
  the mask is `false` and `other` where it is `true`. Emission:
  `a < b`, `a <= b`, `a > b`, `a >= b`, `a == b`, `a != b`,
  `any(v)`, `all(v)`, `!v`, `select(a, b, mask)`. A scalar select
  is the conditional `?:` of K9 and gets no function.
- **K27 — Swizzles and factories.** Rev 1, 2026-08-25 (the factory
  root, EG11). Rev 2, 2026-08-25: every swizzle is a read accessor on
  subscript R37, so an author writes `v.xy`. Its read records as the
  method of the same name, and the K10 table needs no change. Every
  float and integer vector gains the in-order
  swizzle accessors: on a `Vec3*`, `xy`, `xz`,
  `yz`; on a `Vec4*`, `xy`, `xz`, `xw`, `yz`, `yw`,
  `zw`, `xyz`, `xyw`, `xzw`, `yzw`. Each returns a new
  vector and emits `v.xy` and family. A swizzle outside this set is
  not an accessor, so subscript's checker rejects it before the
  generator runs. `lib/typegpu-types.ts` adds the factories
  `vec3fFrom2(v: Vec2f, z: f32)`, `vec4fFrom2(v: Vec2f, z: f32, w:
  f32)`, `vec4fFrom3(v: Vec3f, w: f32)`, `vec2fSplat(s: f32)`,
  `vec3fSplat(s)`, `vec4fSplat(s)`, and the same six shapes for the
  `i` and `u` families. They emit `vec3<f32>(v, z)`, `vec4<f32>(v,
  z, w)`, `vec4<f32>(v, w)`, `vec2<f32>(s)`, `vec3<f32>(s)`, and
  `vec4<f32>(s)`, with `i32` and `u32` for the other families. The factories join
  the K9 `vec3f` family. A swizzle is never an assignment target,
  because subscript R37 forbids a write accessor on a `@ValueType`
  value class.
- **K28 — The P8 rejections.** Rev 1 adds the slice 2 set: a
  shell with a non-literal body, a shell whose function is a kernel,
  a fence token in a body (`@group`), unbalanced braces, a second
  `wgslDeclarations` call, a shell name that collides with a schema,
  and a `naga` error inside a shell body attributed by name. Rev 0: A `Vec*b` field in a schema (SC5), a
  `Vec*b` in a binding wrapper (PI5), a K25 method on a `Vec*h`
  (the checker, because SC8 declares no arithmetic), and a method
  of a vector class that has no table row (K10, through a scratch
  class edit recorded and reverted). Each with a fixture and one
  diagnostic, except the checker case, whose fixture asserts the
  checker's diagnostic.

## WGSL shells (P8 slice 2)

- **K29 — A WGSL shell is a source function with two bodies.** A
  module-level declaration `const addBias: WgslShellSpec =
  wgslShell(addBiasFn, { body: "return input + SHELL_BIAS;" })`
  marks the module-level function `addBiasFn` as a shell.
  `wgslShell` is a library function in `lib/typegpu.ts` with a real
  body that returns the spec. The generator finds every module-level
  `wgslShell` call (as PI1 finds `computePipeline`), reads the
  function from the `FuncRef` argument and the WGSL statements from
  the literal `body`. A shell is a helper under K2: value-type
  parameters, a value-type or `void` return, no layout class, no
  `ComputeInvocation`. The generator writes the WGSL `fn` line from
  the function's typed signature (K4 types, K12 spellings) and
  inserts the `body` statements, indented, as the function body. It
  never walks the function's subscript body. The subscript body is
  the host implementation: the CPU lane runs it (CL1), and a live
  program compares the GPU result against it. A kernel or a helper
  calls a shell by its name. A shell with no caller in any kernel's
  call graph is not emitted. A non-literal `body`, a non-`FuncRef`
  function, a declaration inside a function, and a shell whose
  function is a kernel (PI1 names it) are diagnostics.
- **K30 — Raw declarations and the fence.** A module-level
  `wgslDeclarations("const SHELL_BIAS: u32 = 7u;")` call adds WGSL
  text above the generated declarations of every WGSL module of the
  program. A program has at most one such call. Every shell body
  and the declaration text pass one lexical fence before emission:
  the generator tokenizes with WGSL's blankspace set and rejects the
  identifiers `override`, `workgroupBarrier`, `storageBarrier`,
  `textureBarrier`, the attribute pairs `@group` and `@binding`, the
  sequence `var<`, and a body whose braces do not balance. A shell
  or declaration name equal to a generated declaration (a schema, a
  binding, a kernel, a constant) is a diagnostic. The fence is
  lexical and nothing more. `naga` validates the composed module
  (K15).
- **K31 — A `naga` error inside a shell is attributed.** The emitter
  records the line span of every shell body and of the declaration
  text inside the emitted module. When `naga` reports an error on a
  line inside a span, the harness prefixes the diagnostic with the
  shell name (`shell addBias:`) or `declarations:`. A line outside
  every span stays a generator defect (K15). The module order is K14's.
- **K32 — Enums.** Rev 0, 2026-10-30 (P17). A kernel or helper can
  use an `enum` type (subscript §200) as a parameter, local, or
  result type, and read its members. The type emits as `u32`, or as
  `i32` when a member is negative. A member emits as its suffixed
  value. The checker limits member values to the `i32` range
  (subscript S100 for a value outside it, S008 for an implicit value
  that overflows), so every value fits the chosen type and the
  emitter needs no range check. `m as u32` and `m as i32` on an enum value emit as the
  value itself, converted when the types differ. A `switch` over
  every member with no `default` emits the last arm as `case <v>,
  default:`, because WGSL needs a `default` and the host traps on a
  value that is not a member. An enum field in a schema stays an SC3
  diagnostic.
- **K33 — Helper names.** Rev 0, 2026-10-30 (P17). A helper's WGSL
  name is its source name (K14 Rev 9), with three forms that the
  emitter names itself. Each instance of a generic helper (subscript
  §149, §208) is `<name>_<type>` with one underscore-joined part per
  type argument, in argument order (`id_f32`, `pair_f32_u32`). A
  method of a user `@ValueType` class used as a helper is
  `<Class>_<method>`, with the receiver as the first parameter
  `self_: <Class>` (K14 maps the reserved word `self`), passed by
  value (K13). A method that writes a
  field of `this` is a diagnostic, because a by-value receiver loses
  the write. A local function (subscript §207) is
  `<enclosing>_<name>`. A generated name that equals another
  declaration's name is the K14 Rev 9 diagnostic. A call through an
  interface constraint `T extends I` resolves to the method of the
  type argument and is named by this rule.

## Calls and evaluation order (P22)

- **K14 Rev 10 — The struct closure.** 2026-11-28. A module declares
  every struct that a referenced struct names, through any depth of
  struct members and `FixedArray` elements. The closure is the same
  for a compute module and a render module. A compute module keeps
  first-use order, with an array element in the position of its
  member. A render module keeps its Rev 9 order and appends the
  closure. Measured at `e758f5d`: a
  `FixedArray<Item, 2>` field emitted `array<Item, 2u>` with no
  declaration of `Item`, and `naga` gave `no definition in scope for
  identifier: Item`.
- **K34 — Default parameter values.** Rev 0, 2026-11-28. A helper
  parameter can declare a default value. A call that omits the
  argument emits the default expression at the call site, in the
  position of the parameter. The WGSL function declares every
  parameter. An explicit argument always wins: `pair(a, 0)` passes
  `0`. The default expression is in the K9 set and reads no
  parameter. Any other default is a K34 diagnostic that names the
  helper and the parameter. The generator checks every default of a
  called helper at each call, with or without an explicit argument.
  The rule covers every call form with
  declared parameters: a helper function, an instance of a generic
  helper, a method of a `@ValueType` class, a local function, and a
  schema constructor. Measured at `e758f5d`: `pair(tick())` against
  `pair(a: u32, b: u32 = 7)` emitted one argument, and `naga` gave
  `ArgumentCount { required: 2, seen: 1 }`.
- **K35 — The evaluation order is the source order.** Rev 0,
  2026-11-28. The emitted WGSL evaluates the parts of an expression
  in the subscript order. A receiver comes before its arguments.
  Arguments go left to right. A left operand comes before a right
  operand. The right operand of `&&` or `||` runs only when the left
  operand does not decide the result. WGSL evaluates the text it
  receives in the same order *(docs)*.

  Three emissions move a part away from its source position: a
  prelude (K9 lowers `?:` to statements before the expression), a
  builtin whose WGSL operand order differs from the method order
  (`step` and `smoothstep`, K25 Rev 1), and a schema construction
  that passes the arguments in field order (K9 Rev 2). The emitter
  finds every such emission through two facts per part. A part
  *writes* when it holds a helper call, a shell call, an atomic
  write, a texture store, an assignment, or an update. A part
  *reads* when it reads a `var` local, a binding, a private or
  workgroup variable, or when it writes. Rev 1, 2026-11-28: a read
  of a written parameter (K8 Rev 1) stays in place. No part of one
  expression can write a function local, because K7 admits no
  assignment as a value and a helper takes its arguments by value.

  Rule 1: part A precedes part B in the source, and the emission of
  B runs before the text of A. If A writes and B reads, or A reads
  and B writes, the emitter stores A in `let _g_operand_<n>` in the
  prelude, before the statements of B, and uses the name in place of
  A. The index counts from 0 in each function. The emitter never
  stores a texture or a sampler, because a WGSL `let` takes a
  constructible type *(docs)*. A binding field of those kinds is
  pure.

  Rule 2: if the right operand of `&&` or `||` has a prelude, the
  emitter lowers the operator to `var _g_logic_<n>: bool = <left>;`
  and an `if` on `_g_logic_<n>` (`!_g_logic_<n>` for `||`) that
  holds the prelude and the assignment of the right operand.

  An expression with no such conflict emits the same text as before
  this rule. Measured at `e758f5d`: `pair(tick(), k == 0 ? tick() :
  0)` ran the second `tick()` first, `nextVec().step(edgeVec())` ran
  `edgeVec()` first, and `k != 0 && (k == 0 ? tick() > 0 : false)`
  ran `tick()` at `k == 0`.
- **K36 — Matrix columns.** Rev 0, 2026-11-28. `Mat2x2f`,
  `Mat3x3f`, and `Mat4x4f` hold their columns as the fields `c0` to
  `c3` (SC5). A WGSL matrix has no named member, and a column is
  `m[i]`. A read or a write of the field `c<i>` of a library matrix
  emits `<matrix>[<i>u]`, through any depth: `m.c1.y` emits
  `m[1u].y`, and `n.c0 = v` emits `n[0u] = v;`. The emitter decides
  by the class (SC5), never by the field name. The rule covers each
  root that holds a matrix: a local, a parameter, a schema field, a
  `FixedArray` element, a binding, a module constant, a private or
  workgroup variable, and a call or method result (`(m * m)[0u]`).
  subscript rejects a column write through a binding element or an
  accessor (S100, a write through a copy). Measured at `0cff83e`:
  `n.c0.x = 9.0;` and `m.c0.x + n.c1.y` emitted `n.c0.x = 9.0f;`
  and `m.c0.x + n.c1.y`, the generator exited 0, and `naga` gave
  `invalid field accessor`.

- **K37 — A binding as a helper argument.** Rev 0, 2026-12-11.
  Source: a request of 2026-12-11 from a downstream renderer. Its
  portable pass and its tiled pass have different layout classes and
  must compute the same pixels from one light loop. K5 rejects a
  `Storage<T>` helper parameter as a reference class, and K2 rejects
  a layout class parameter (measured by the requester at `ee0a467`).
  1. A parameter of a module-level helper function can have the type
     `Storage<T>` or `Uniform<T>` (PI5). This rule calls it a binding
     parameter. A generic helper (K33) can have a binding parameter.
     K2 and K5 keep every other reference class, layout class, and
     invocation class out of a helper.
  2. The argument of a binding parameter is `res.<field>`, where
     `res` is the layout parameter of the entry and the field has the
     type of the parameter. In a helper, the argument can also be a
     binding parameter of that helper. Any other argument is a K37
     diagnostic that names the helper and the parameter.
  3. The body uses a binding parameter only in the PI6 forms: an
     index read, `length()`, the read accessor `$`, and a K37
     argument. Any other use is a K37 diagnostic, for example a local
     initializer, a return, or a comparison.
  4. The emitter specializes the helper for each set of bindings that
     the calls of one module pass. The specialized WGSL function has
     no parameter for a binding parameter. Its body reads the module
     variable of the binding, with the PI6 Rev 1 name.
  5. The WGSL name of a specialized helper is the K33 name, then
     `_<binding>` for each binding parameter in parameter order.
     `<binding>` is the WGSL name of the module variable. A module
     emits one function for each name. A name equal to another
     declaration, or one name for two binding sets, is a K14
     diagnostic that names the specialized helper.
  6. A `MutStorage<T>` helper parameter is a K37 diagnostic, so a
     helper never writes through a binding. A method of a
     `@ValueType` class and a local function with a binding parameter
     are K37 diagnostics. A default value on a binding parameter is a
     K34 diagnostic.
  7. The layout classes, the binding indices, and the support module
     do not change. On the host lane (CL2), the helper takes the
     wrapper object and runs its source body.
  Tests: `programs/b45-binding-helper.ts` holds the render pair of the
  request: a portable pipeline over `Texture2d<f32>` and a tiled
  pipeline over `InputAttachment<f32>`. Both fragment entries call one
  helper that loops over a `Storage<T>` with a count from a
  `Uniform<T>`. The program also holds two compute pipelines with
  different layout classes and different field names. They call one
  helper, and that helper passes its binding parameter to a second
  helper. The WGSL goldens show one specialized function for each
  binding set, and the binding indices of the layout classes. Each
  rejection of rules 2, 3, and 6 has a fixture in
  `crates/typegpu-gen/tests/fixtures/reject`. A write through a
  `Storage<T>` parameter has a fixture that asserts the checker
  diagnostic. `programs/x41-live-binding-helper.ts` renders the
  portable pass and the tiled pass on Metal with the same lights and
  prints whether the read-back pixels are equal. It runs under dev
  and ship. Red: b45 fails with the K5 diagnostic before K37.
  Rev 1, 2026-12-19. Source: a request of 2026-12-19 from a
  downstream renderer. Two fragment entries of one occlusion pass,
  and a portable and a tiled light pass with different layout
  classes, must share one function that reads a depth image and an
  occlusion image. Measured by the requester at `e385edd`: a
  `TextureDepth2d` helper parameter gives "K5: reference class
  `TextureDepth2d` is not a kernel value type", and a
  `Texture2d<f32>` parameter gives the same diagnostic.
  8. A binding parameter can also have a read-only texture or sampler
     wrapper type: `Texture2d<T>`, `Texture2dArray<T>`,
     `TextureDepth2d`, `TextureDepthCube` (TX1, TX13, TX15, TX19),
     `Sampler`, or `ComparisonSampler` (TX2, TX15). Rules 2, 4, 5,
     6, and 7 apply without change. `StorageTexture2d<F>`, the read
     and read-write storage texture wrappers, and
     `InputAttachment<T>` stay K5 diagnostics.
  9. The body uses a texture parameter only as the receiver of a
     method of its wrapper (TX3, TX13, TX16, TX19), and a sampler
     parameter only as the sampler argument of such a method. Both
     can also be a K37 argument. Any other use is a K37 diagnostic,
     for example a local initializer, a return, or a comparison. The
     stage rules of the method do not change: `sample` and
     `sampleCompare` in a helper that a vertex or compute entry
     reaches stay diagnostics.
  10. Tests: `programs/b53-texture-helper.ts` declares two render
      pipelines with different layout classes and field orders. Both
      fragment entries call one helper with a `Texture2d<f32>`
      parameter, a `Sampler` parameter, and a `TextureDepth2d`
      parameter. The helper passes the depth parameter to a second
      helper that calls `load`. The WGSL goldens show one specialized
      function for each binding set. The request probe `depthAt` is
      one of the helpers. A third render pipeline in b53 has one
      fragment entry over a layout with two `Texture2d<f32>` fields, a
      `Texture2dArray<f32>`, a `TextureDepthCube`, a
      `ComparisonSampler`, and a `Uniform<T>`. It calls one helper
      twice with the two `Texture2d<f32>` fields, so the module holds
      two specializations of one helper. It calls a helper that takes
      the `Uniform<T>` and the `Texture2dArray<f32>` and calls `load`,
      and a helper that takes the `TextureDepthCube` and the
      `ComparisonSampler` and calls `sampleCompare` and
      `sampleCompareLevel`. `programs/x48-live-texture-helper.ts`
      renders both pipelines on Metal into two `rgba16float` targets
      from the same textures, and prints whether the read-back pixels
      are equal and equal to the expected values. It runs under dev
      and ship. The host lane runs the helper with the wrapper
      objects in a b53 `host:` line, if the program has a
      host-runnable pipeline. Each rule 9 rejection (a local
      initializer, a return, and a comparison) and a
      `StorageTexture2d<F>` parameter has a fixture in
      `crates/typegpu-gen/tests/fixtures/reject`. Red: b53 fails with
      the K5 diagnostic before Rev 1.

- **K38 — `discard()` in a fragment kernel.** Rev 0, 2026-12-18.
  Source: a request of 2026-12-18 from a downstream renderer. Alpha
  test cards for leaves, grass, and fences need a fragment that stops.
  Measured by the requester at `74788c2`: `discard()` in a fragment
  function gives ``error[S016]: unknown function `discard` ``.
  1. `discard(): void` is a library free function in `typegpu.ts`.
     The generator emits the WGSL statement `discard;` at the place of
     the call.
  2. The call is legal only as an expression statement. The
     subscript checker rejects a use as a value before the generator
     runs: ``S100: a `void` expression is only allowed as an
     expression statement``. The checker lowers `return discard();` in
     a `void` function to the call and a bare return, and the
     generator emits `discard;` and `return;`. WGSL accepts a
     statement after `discard`. A `discard()` in a `for` initializer
     or step is a K38 diagnostic: the call is legal only as a
     statement in a body.
  3. The call is legal in a fragment kernel body and in a helper that
     only fragment kernels reach. The generator decides per pipeline
     module. If the vertex or the compute entry of a module reaches
     the call, directly or through helpers, the result is a K38
     diagnostic. The message names the entry function, its stage, and
     the call position. A WGSL shell body (K29) is WGSL text, and the
     generator does not inspect it for `discard`. `naga` (K15) rejects
     `discard` in a shell that a vertex or a compute entry reaches.
  4. The rule applies to each fragment form: one `Vec4f` result
     (RN11) and a result class of color outputs (RN23). WGSL treats
     `discard` as a demote to a helper invocation *(docs)*, so the K22
     uniformity analysis does not change. A `discard` in a compute
     kernel never reaches K22, because rule 3 rejects it first.
  5. The host body of `discard()` traps with K38. A fragment body
     that reaches the call on the host stops there with a named
     trap.
  6. The name `discard` stays in the WGSL reserved names (K14).
- **K39 — The discard programs.** Rev 0, 2026-12-18.
  1. `b49-fragment-discard` declares three render pipelines. The
     first fragment kernel calls `discard()` in an `if` body. The
     second fragment kernel calls a helper that calls `discard()`. The
     third fragment kernel returns an RN23 result class with two color
     outputs and calls `discard()`. The WGSL goldens show `discard;`
     at each place. `naga` validates each golden. The program prints
     the entry names and the target formats. It creates the three
     pipelines in one PI14 validation scope and prints the result.
  2. `x45-live-discard` draws a quad that covers a 4x2
     `rgba8unorm` target with a `depth32float` attachment. The clear
     color is `(0, 0, 1, 1)` and the clear depth is 1. The fragment
     kernel discards when a varying `side` is below 0.5. `side` runs
     from 0 at the left edge to 1 at the right edge, so the pixel
     centers of the left half get 0.125 and 0.375. The quad depth is
     0.25.
     The program reads the color target and the depth image. The
     depth image is read through `TextureDepth2d.load` in a compute
     kernel. The left half holds the clear color and the depth 1. The
     right half holds the drawn color and the depth 0.25. The program
     runs under dev and ship.
  3. Rejections, each red, in
     `crates/typegpu-gen/tests/fixtures/reject`: `discard()` in a
     vertex kernel, in a helper that a compute kernel calls, in a
     helper that both the vertex and the fragment kernel call, and in a
     `for` step (K38). A trap fixture shows the K38 host trap.
  4. `docs/from-typegpu.md` lists `discard()` in its render pipeline
     section.
  Red: b49 fails with S016 before K38.
- **K40 — Derivative builtins in a fragment kernel.** Rev 0, 2026-12-18.
  Source: a request of 2026-12-18 from a downstream renderer. A leaf
  material needs an explicit mip level from the screen footprint of a
  texture coordinate, and a tangent basis from the derivatives of a
  position. Measured by the requester at `e141ef3`: `dpdx(uv)` gives
  `error[S016]: unknown function 'dpdx'`. The requester used WGSL
  shells (K29) with false host bodies, and Tint rejected a shell call
  in a branch on a sampled value at pipeline creation: "'dpdx' must
  only be called from uniform control flow".
  1. `dpdx`, `dpdxCoarse`, `dpdxFine`, `dpdy`, `dpdyCoarse`,
     `dpdyFine`, `fwidth`, `fwidthCoarse`, and `fwidthFine` are
     library free functions in `typegpu.ts` with the signature
     `<T>(value: T): T`. The generator emits the WGSL builtin of the
     same name with the emitted argument.
  2. `T` must be `f32`, `Vec2f`, `Vec3f`, or `Vec4f`. Another type is
     a K40 diagnostic that names the function and the type.
  3. The call is legal in a fragment kernel body and in a helper that
     only fragment kernels reach. The generator decides per pipeline
     module, with the same reach check as K38 rule 3. If the vertex or
     the compute entry of a module reaches the call, directly or
     through helpers, the result is a K40 diagnostic. The message
     names the entry function, its stage, and the call position.
  4. The call must be in uniform control flow. The generator applies
     the K22 analysis to each fragment kernel and to each helper that
     a fragment kernel reaches. A fragment input, a varying, and a
     texture result are non-uniform, the same as a builtin and a
     storage read in K22. A helper parameter is non-uniform. A
     violation is a K40 diagnostic that names the call position and
     the non-uniform value. Each of these cases is a violation:
     a. a derivative call under an `if`, `while`, `for`, `do...while`,
        or conditional expression with a non-uniform condition;
     b. a derivative call after a `return` under a non-uniform
        condition in the same function;
     c. a derivative call in a loop that a `break` or a `continue`
        under a non-uniform condition leaves;
     d. a derivative call in the right operand of `&&` or `||` when
        the left operand is non-uniform;
     e. a call to a helper that reaches a derivative call, in one of
        the places a to d name. The diagnostic names the helper call
        position and the derivative call position.
     The analysis is conservative: it rejects some uniform programs
     and accepts no non-uniform derivative call. The arguments of a
     derivative call can be non-uniform.
  5. A WGSL shell body (K29) is WGSL text, and the generator does not
     inspect it for derivatives. The backend reports a non-uniform
     derivative in a shell at shader-module creation.
  6. The host body of each derivative function traps with K40. A
     derivative needs the neighbour invocations of a quad, which the
     host does not run.
  7. The texture call `sample` (TX3) also needs uniform control flow.
     This rule does not change TX3: a non-uniform `sample` stays a
     backend error.
- **K41 — The derivative programs.** Rev 0, 2026-12-18.
  1. `b51-derivatives` declares render pipelines whose fragment kernels
     call each of the nine functions of K40 rule 1, with `f32`,
     `Vec2f`, `Vec3f`, and `Vec4f` arguments. One fragment kernel
     calls the helper `leafMip(uv: Vec2f, size: f32): f32`, which
     returns `log2(max(1, size * max(dpdx(uv).length(),
     dpdy(uv).length())))`. One fragment kernel calls a derivative
     inside an `if` on a `Uniform<T>` value. The WGSL goldens show
     each builtin. `naga` validates each golden. The program creates
     the pipelines in one PI14 validation scope and prints the result.
  2. `x47-live-derivatives` draws a quad that covers an 8x2
     `rgba16float` target. A varying `ramp: Vec2f` is `(0, 0)` at the
     top left corner and `(1, 1)` at the bottom right corner, so the
     pixel centers get `((x + 0.5) / 8, (y + 0.5) / 2)`. The fragment
     kernel writes `(dpdx(ramp.x), dpdy(ramp.y), fwidth(ramp.x +
     ramp.y), leafMip(ramp, 8))`. The program reads the target and
     checks `0.125`, `0.5`, `0.625`, and `2` at each pixel, within
     `0.001`. The program runs under dev and ship.
  3. Rejections, each red, in
     `crates/typegpu-gen/tests/fixtures/reject`: a derivative in a
     vertex kernel and in a helper that a compute kernel calls (rule
     3), an `i32` argument (rule 2), and one fixture for each rule 4
     case: a derivative under an `if` on a sampled value, under a
     `while`, a `for`, and a `do...while` with a non-uniform
     condition, and under a conditional expression with a non-uniform
     condition (4a); a derivative after a non-uniform `return`, and
     after a loop that holds a non-uniform `return` (4b); a derivative
     in a loop that a non-uniform `break` leaves, in a loop that a
     non-uniform `continue` leaves, and in a `switch` case after a
     non-uniform `break` (4c); a derivative in the right operand of
     `&&` and of `||` with a non-uniform left operand (4d); a call
     under an `if` on a varying to a free helper and to a method of a
     `@ValueType` class that calls a derivative (4e). A trap fixture
     shows the K40 host trap.
  4. `docs/from-typegpu.md` lists the derivative functions in its
     render pipeline section and removes them from the list of
     missing features.
  Red: b51 fails with S016 before K40.

## Diagnostics

- **K17 — Each rejection is a named diagnostic with a red fixture
  (T7).** A diagnostic cites the rule it enforces (K5, K9, K10, K11,
  K12, K7, K4), never this rule. A fixture header names that rule and
  the fixture reaches that rule's check and no earlier one. The P2
  set: a `string` local, a `T[]` parameter, a
  reference-class local, a lambda, a recursive helper, a helper that
  takes a layout class, a `Math` member outside K11, a cast to `f64`,
  a template string, an `f16` field read, a method outside K10, a
  statement outside K7, a kernel signature outside K1, a literal
  outside K6, a builtin outside PI4, a binding access outside PI6.
  Each names its rule id and the author as the owner. `await` in a
  kernel fails subscript's checker before the generator runs (an
  `async` function is not a function value), and its fixture asserts
  the checker's diagnostic.
