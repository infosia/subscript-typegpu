# Block: library (LB-rules)

P15 contract. Rev 0, 2026-09-01. Rev 1 (LB1, LB3: the ui module),
2026-09-05. Rev 2 (LB1: import-reachable loading), 2026-09-05. Rev 3
(LB5: application modules), 2026-11-23. Rev 4 (LB5 Rev 1: one
flat directory), 2026-11-23. Rev 5 (LB5 Rev 2: module paths), 2026-11-23. Rev 6 (LB6: pipeline
declarations in application modules), 2026-12-04. Plan §8 P10 slice 2, §8 P15, and §8 U1 govern the
module set. Kernel-subset rules are `kernel.md`
(K-rules).

- **LB1 — The module set is registered.** Rev 2. The script-facing
  library modules are `typegpu.ts`, `typegpu-types.ts`,
  `typegpu-color.ts`, `typegpu-noise.ts`,
  `typegpu-radiance-cascades.ts`, `typegpu-sdf.ts`, `typegpu-sort.ts`,
  `typegpu-ui.ts` and `typegpu-ui-atlas.generated.ts` (from U1,
  `ui.md`), and the generated mirrors. The generator and the harness
  register every module by name, in the harness load order. Rev 2: a
  program compiles with the core set (the two mirrors, `webgpu.ts`,
  `typegpu-types.ts`, `typegpu.ts`) and with the registered modules
  its import declarations reach, transitively, and with no other
  module. The loaders read the `from "./<module>"` specifiers of the
  program and of each loaded module. A program that imports no
  module beyond the core set compiles as it did before any module
  existed. Measured cause (U2, `specs/tracking/build-time.md`): with
  every module loaded, the ui module doubled the per-program compile
  on both tiers.
- **LB5 — Application modules load from disk.** Rev 2, 2026-11-23.
  An application module is a source file that the program reaches
  through a relative import and that is not a registered module.
  The loaders (the harness and the generator) collect the
  application modules before the first check. Subscript keys a
  module by its path (subscript `compiler.md` §354). The loaders use
  its public resolver, `subscript_compiler::resolve_module_specifier`,
  and its `module_key`. No other code here resolves a specifier.
  1. The loaders read the import specifiers of the entry and of each
     application module, transitively.
  2. **The root.** The walk starts with the entry's directory as the
     root. A relative specifier (`./` or `../`) resolves against the
     name of the importing file with the resolver. The result is a
     key, the file is `<root>/<key>.ts`, and its source file name is
     `<key>.ts`. If a key starts with `..`, the root moves up by the
     largest count of leading `..` segments, every name gains the
     matching directory prefix, and the walk starts again. When the
     walk ends, no key starts with `..`. This is the root rule of
     subscript §354 rule 8, so `subscript run` and these loaders give
     one program the same names.
  3. **The entry's directory.** Let `<dir>` be the entry's directory
     relative to the root, with a trailing `/`, or empty when the root
     is the entry's directory. The entry's name is `<dir><stem>.ts`.
     The registered modules (LB1) and the entry's support module sit
     in the entry's directory: the key of a registered module is
     `<dir>` followed by its `LIBRARY_ORDER` name without `.ts`, and
     the support key is `<dir><stem>.typegpu`. A resolved key equal
     to one of these keys never reads the disk. The registered module
     wins over a file with the same key. A file in another directory
     reaches them through the path to the entry's directory, for
     example `../typegpu` from `world/chunk.ts` when the entry is
     `main.ts`. Every check that identifies a registered module or the
     support module compares these keys.
  4. A specifier that is not relative, a key whose file does not
     exist, or a key that names a directory adds no file. The
     compiler then reports S100 at the import site.
  5. The application modules load after the library modules and
     before the entry. The order is a depth-first post-order over the
     import declarations in source order: a module loads after the
     modules it imports. A key that the walk already reached is not
     visited again, so an import cycle ends at that module.
  6. The development tier, the shipping tier, the generator CLI, and
     the window host use the same loader.
  7. **One name in two modules.** Kernel code can reach two free
     functions with one source name. If each one is declared in an
     application module, the generator emits each as
     `<name>_<key>` through the WGSL identifier mapping. In every
     other case (a declaration in the entry, a method, a module
     constant, a registered module, or an alias that equals another
     WGSL name) the generator reports K14. It never emits one WGSL
     declaration for two source declarations. Two value classes with
     one name are rejected for the whole program, whether or not a
     kernel reaches them.
  8. **The support module from an application module.** An
     application module can import the entry's support module through
     the path to the entry's directory, for example
     `../main.typegpu` from `sub/tile.ts`. The entry and any number of
     application modules can import it in one program. The generator
     treats every import whose resolved key is the support key as one
     support import.

  Open: one file that two spellings reach (another letter case on a
  file system that ignores case, or a symbolic link) gets two keys and
  loads twice. Subscript §354.4 open item 1 records the same case.

  An application module follows LB2: the entry's pipeline can call
  a K2 helper or pass a kernel that an application module defines.
  LB6 governs a pipeline declaration in an application module and
  the support module of an application module.

  Programs: `b28-app-modules` imports `./m28-tile`, which imports
  `./m28-tile-size` (`testing.md` T1). `b30-module-paths` imports
  `./m30/util` and `./m30/inner/util`. The two modules have one base
  name, and each declares a K2 helper with one name. `m30/inner/util.ts`
  imports `../util`, and `m30/util.ts` imports `../typegpu`.
  CLAUDE.md "No local or sibling paths" forbids a path that escapes
  the repository root. `tools/hygiene.sh` resolves each relative
  import specifier of a file below `programs/` and rejects it only
  when it leaves `programs/` (`testing.md` T25).
  The entry prints a value from each module on both tiers. Its compute pipeline calls both helpers,
  and its WGSL golden holds both. Harness fixtures cover an entry in
  a subdirectory that imports `../shared/x`, a module outside the
  entry's directory that imports the library and the entry's support
  module, and an application module that imports the support module
  while the entry imports it too. Reds: a missing module
  (`./sub/missing`) and `./typegpu` from a subdirectory each give
  S100 at the import site. A generator test covers rule 7 in a render
  pipeline. K14 reds cover an entry helper and a module helper with
  one name, and an alias that equals another WGSL name.

  Rev 1 measurement (2026-11-23, subscript `31e14f1c`): the checker
  keyed a module by its base name, so `./sub/a` was S100 and the
  importer's directory was not read. Rev 1 loaded `./<name>` files
  from the entry's directory only. Subscript §354 (change request
  R42) keys a module by its path, and Rev 2 adopts its resolver.
- **LB6 — An application module owns its pipeline declarations.**
  Rev 0, 2026-12-04. Source: a feature request of 2026-12-04. A
  rendering framework ships a material as one source module that
  holds its schema, kernels, pipeline declaration, and factory. A pipeline
  declaration is a module-level `computePipeline`,
  `renderPipeline`, `renderPipelineL`, or `renderPipelineInstanced`
  declaration (PI1, RN1).
  1. **The support key of a module.** For each application module
     with the key `K` (LB5), the support key of the module is
     `K.typegpu`. The entry's support key stays `<dir><stem>.typegpu`
     (LB5 rule 3). A support key never reads the disk.
  2. **The discovery check.** The generator and the harness poison
     every support key: the entry's key and the key of each
     application module (SC1a Rev 2). A resolved import key that ends
     in `.typegpu` and that is not one of these keys adds no file. The
     compiler then reports S100 at the import site (LB5 rule 4).
  3. **Ownership.** A pipeline declaration belongs to the module that
     declares it. Its PI8 and RN10 exports go to the support module of
     that module. The EG1 resources of its layout classes and its
     `create<Name>BindGroup<g>` factories go there too. No other
     support module holds them. A program with no pipeline declaration outside the
     entry generates the same entry support module text as before
     this rule.
  4. **Schema constants.** The entry's support module emits the SC11
     constants as before this rule. The support module of an
     application module emits the SC11 constants of each schema that
     an import of its key names.
  5. **Imports.** Any module can import any support key of the
     program. The generator groups the imported names by the resolved
     key. An imported name that the support module does not export is
     an SC1 or SC3 diagnostic (SC1a). The diagnostic keeps the position
     of the class or the field. A note gives the import declaration in
     the importing module and names the support key. The harness and
     the window host run the generator only when an import resolves
     to a support key, as before this rule.
  6. **Identity.** A pipeline is identified by its module key and its
     name. Two modules can each declare a pipeline with one name. The
     WGSL spans, the CL2 host simulation, and the K16 golden use this
     pair. Two kernel functions with one name in two modules can each
     be an entry point of a pipeline, for example `vertexMain` in two
     materials. If one WGSL module reaches both functions, the
     generator reports K14 (K14 Rev 9).
  7. **One layout class, one support module.** If pipelines whose
     declarations go to two support modules use one layout class, the
     generator reports PI8. The diagnostic names the class and the two
     support keys. The reason: each support module declares its own
     `<Layout>Resources` class.
  8. **The support module's imports.** A support module imports the
     registered modules through the relative path from the directory
     of its key to the entry's directory. The resolver
     (`resolve_module_specifier`) gives the LB5 rule 3 key for each
     path.
  9. **Files.** The WGSL golden of the declaration `<name>` in the
     module with the key `K` is `<root>/K.<name>.wgsl` (K16 Rev 1).
     For the entry this is `<stem>.<name>.wgsl`, as before this rule.
     The WGSL of a module pipeline also holds the K30 declarations and
     the shells of the entry. Two entries that reach one module
     compare their generator text with the same golden. The two texts
     are equal only when the two entries give the same K30
     declarations and shells. The CLI writes `<output>/K.typegpu.ts` and
     `<output>/K.<name>.wgsl` for each application module that has a
     support module, and makes the directories. It writes the
     entry's files as before this rule.

  Compute and render declarations follow one rule, because discovery,
  emission, and goldens share one code path for both.

  Programs: `b35-module-pipelines` imports a framework material
  `./m35/framework/unlit` and an application material
  `./m35/app/unlit`. The two modules have one file stem in two
  directories. Each declares a private render pipeline named
  `surface`, imports names from its own support module, and exports a
  factory. `m35/app/unlit.ts` imports `../framework/unlit` too, so two
  import paths reach the key `m35/framework/unlit`. The application
  material binds a color uniform. The goldens are
  `programs/m35/framework/unlit.surface.wgsl` and
  `programs/m35/app/unlit.surface.wgsl`. The entry creates both
  pipelines on both tiers and prints their generated facts.
  `x32-live-module-pipelines` draws each material into its own half
  of one `rgba8unorm` target, reads one interior pixel of each half,
  and compares each with the expected color of its material.

  Generator tests (fixtures in a temporary directory):
  - two generate calls over one program give identical output;
  - a misspelled support export: the diagnostic of rule 5;
  - one layout class in two support modules: the PI8 diagnostic of
    rule 7;
  - a compute declaration in an application module: its PI8 exports
    in the module's support module, and its host simulation found by
    the module key and the name;
  - `./missing.typegpu` from an application module: S100 at the
    import site (rule 2);
  - the entry imports a name from the support module of an
    application module (rule 5).

  The red: before this rule, the import of `./unlit.typegpu` from
  `m35/framework/unlit.ts` gives S100. `specs/tracking/p25-module-pipelines.md`
  holds the run.
- **LB2 — Module GPU code is kernel-subset code with real host
  bodies.** A module can define K2 helpers, value classes, module
  constants, and kernels. A program imports a module kernel and
  passes it to `computePipeline` (measured, P15 slice 2).
- **LB3 — A module trap has a documented rule id.** A trap prints
  the rule id, the method, the values, and `(author)`, then stops.
  Rev 1. The trap table: `SORT1` — a sort driver received a length
  or a pass index outside its stated domain. `UIT1`, `UIT2`, `UIT3`, `UIT4` —
  the ui module's traps, defined in `ui.md` UI18. A trap id that is
  not in this table is a defect.
- **LB4 — Module tests.** Every exported GPU function is reached by
  a generator test that compiles and `naga`-validates a kernel.
  Every trap has a demonstrated red: a test drives the trap and
  observes the message.
