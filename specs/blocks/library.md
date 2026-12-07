# Block: library (LB-rules)

P15 contract. Rev 0, 2026-09-01. Rev 1 (LB1, LB3: the ui module),
2026-09-05. Rev 2 (LB1: import-reachable loading), 2026-09-05. Rev 3
(LB5: application modules), 2026-11-23. Rev 4 (LB5 Rev 1: one
flat directory), 2026-11-23. Rev 5 (LB5 Rev 2: module paths), 2026-11-23. Rev 6 (LB6: pipeline
declarations in application modules), 2026-12-04. Rev 7 (LB5 Rev 3:
the caller names the module directory), 2026-12-05. Plan §8 P10 slice 2, §8 P15, and §8 U1 govern the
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
- **LB5 — Application modules load from disk.** Rev 4, 2026-12-07
  (rule 7a). Rev 3, 2026-12-05.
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
  3. **The module directory.** Rev 3, 2026-12-05. A loader takes an
     optional module directory `M`, a directory on disk. If the caller
     names no `M`, `M` is the entry's directory. If `M` is not a
     directory, the loader returns an error that names it. The
     registered modules (LB1) sit in `M`. The loader canonicalizes
     `M` and the entry's directory. If `M` is outside the entry's
     tree, the keys hold the path from their deepest common
     ancestor.
     - The walk of rule 2 starts at the deepest directory that holds
       both the entry's directory and `M`. Then the root moves up by
       rule 2.
     - Let `<m>` be `M` relative to the root, and `<dir>` the entry's
       directory relative to the root. Each has a trailing `/`, or is
       empty when it is the root. The entry's name is `<dir><stem>.ts`.
     - The key of a registered module is `<m>` followed by its
       `LIBRARY_ORDER` name without `.ts`. The support key of the
       entry is `<dir><stem>.typegpu`.
     - A resolved key equal to one of these keys never reads the
       disk. The registered module wins over a file with the same key.
       Every check that identifies a registered module or the support
       module compares these keys.
     - Each file reaches the registered modules through the path from
       its own directory to `M`. For example, if `M` is the parent of
       `lib`, `lib/unlit.ts` writes `../typegpu`, and `lib/a/n.ts`
       writes two parent segments before `typegpu`. The path depends on the location of the
       file and on `M` only. An import that moves the root changes the
       prefix of each key, not a specifier.
     - If the caller names no `M`, the keys are the keys of Rev 2. No
       program of this repository changes.
     - Rev 2 put the registered modules in the entry's directory. A
       library directory that two entry directories share then had no
       path to them that was correct for both. The source is a
       downstream request of 2026-12-05. subscript declined a bare specifier
       (`language-request.md`), because the host selects the name of
       each file (subscript §354.4 item 2). A key at the root of rule
       2 does not meet the request, because that root moves with the
       imports of the program.
  3a. **The inputs.** Each public loader that takes a program path has
     a sibling with the suffix `_in` that also takes `M`:
     `subscript_typegpu_gen::load_program_files_in` and
     `generate_files_in`, and the harness functions `program_files_in`,
     `generated_wgsl_in`, `load_program_in`,
     `load_program_with_exports_in`, `run_dev_in`,
     `run_dev_with_coverage_in`, and `run_ship_in`.
     `subscript_typegpu_gen::entry_directory` returns the directory of
     an entry path, or `.` for a bare file name. The function with no suffix calls its sibling with
     the entry's directory. The generator CLI and the harness binary
     take `--modules <dir>`. The window host takes the same option
     where it takes a program path.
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
     declaration for two source declarations. Rule 7a governs a class.
  7a. **One class name in two modules.** Rev 4, 2026-12-07. Source: a
     request of 2026-12-07 from a downstream renderer (pins
     `bf75e20`). Each module has its own support module (LB6), so
     only the WGSL struct names of two classes with one name collide.
     1. A GPU class is a value class, a schema class, a varyings
        class, a layout class, or a fragment result class (RN23).
     2. Two program classes with one source name are legal if two
        modules declare them. The entry and each application module
        are modules.
     3. If two GPU classes that item 2 admits share a source name,
        the WGSL struct of each one is `<name>_<key>`. `<key>` is the
        module key of the file that declares the class.
     4. A class with an unshared name keeps its name. No existing WGSL
        golden changes.
     5. Each support module keeps the source names of its own classes
        in its constants, for example `Varyings_STRIDE` and
        `<Layout>Resources`. A diagnostic names the source name.
     6. The checker reports S017 if one module declares two classes
        with one source name.
     7. The generator reports K14 in three cases. A GPU class shares a
        name with a GPU class of a registered module. One support
        module needs the constants of two GPU classes with one name.
        A name `<name>_<key>` equals another WGSL name of the same
        WGSL module. The diagnostic names the class and both keys.
     8. A class that is not a GPU class never reaches WGSL or a
        support module. Its name never gives K14.
     9. The entry is a module for this rule. Rule 7 for a free
        function does not change. No record states why rule 7 keeps
        the entry outside, and no request asks for that change.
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

  Rule 7a tests. `programs/b42-class-names.ts` declares `@ValueType
  class Varyings` and imports `./m42-class-names` and
  `./m42/other`. Each of the three modules declares a class
  `Varyings` and a schema class `Point`, and the two application
  modules each declare a layout class `Inputs`. A render pipeline of
  each module reaches its own classes. The entry prints the
  `_STRIDE` constants of each support module and the RN13 markers on
  dev and ship. Its WGSL goldens show `Varyings_<key>` for each
  module. `programs/x39-live-class-names.ts` draws with two of the
  pipelines on a device and compares the pixels with the host
  rasterizer (RN14). A red for two classes with one name in one
  module gives the checker's S017. K14 reds: a GPU class that shares a
  name with a GPU class of a registered module, one support module
  with both classes, an ambiguous schema import, and an alias that
  equals another WGSL name. A host-only class that shares a name with
  a registered class compiles. Red: b42 gives K14 before rule 7a.

  Rev 3 tests. The fixture directory
  `crates/harness/tests/fixtures/shared-library` is `M` for each test
  below. It holds `lib/unlit.ts`, `lib/a/n.ts`, `fixtures/x.ts`,
  `app/main.ts`, `app/bare.ts`, `app/missing.ts`, and a file
  `typegpu.ts` that does not check. `lib/unlit.ts` imports
  `../typegpu`, `../typegpu-types`, and `../webgpu`. It declares one
  `@ValueType` record and one render pipeline (LB6) that draws a quad.
  `lib/a/n.ts` imports `typegpu-types` through two parent segments. Each of `fixtures/x.ts`
  and `app/main.ts` imports `../lib/unlit`, `../lib/a/n`, and
  `../typegpu`. `app/bare.ts` imports only `../typegpu`.
  `app/missing.ts` imports `../lib/missing`.
  1. A headless test: for each entry, `program_files_in` gives the
     keys `lib/unlit.ts` and `lib/a/n.ts` and the registered keys with
     no prefix. Each entry, `app/bare.ts` included, compiles in the
     development tier. The registered module wins over `typegpu.ts`.
  2. A headless test: `generated_wgsl_in` gives the same relative
     paths and the same bytes for the two entries. `generate_files_in`
     gives the same support module of `lib/unlit.ts` for the two
     entries, and that module imports `../typegpu`.
  3. A headless test: `app/missing.ts` fails with S100 at the import
     site, and the diagnostic names `../lib/missing`.
  4. A headless test: a missing `M` gives the loader error that names
     it.
  5. The live test runs `fixtures/x.ts` and `app/main.ts` with `M`
     under dev and ship. Each reads back the drawn pixels and prints
     `PASS` when they match.
  6. Each function and option of rule 3a has a direct test.
  7. Red at Rev 2, measured. `../typegpu` from an entry resolves to
     the file `typegpu.ts` of the fixture, so the Rev 2 loader reads
     it as an application module and reports its type error. Without
     that file, each entry fails with S100 at `../typegpu` in
     `lib/unlit.ts`.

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
     of its key to the module directory (LB5 Rev 3 rule 3). The resolver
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
