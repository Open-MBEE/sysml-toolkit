# @sysml/wasm

SysML v2 / KerML toolkit for the browser: parsing, semantic checking, interchange JSON (KerML 10.4 compact + full form), KerML expression queries, and PlantUML diagram emission — the [sysmlv2] Rust toolkit compiled to WebAssembly. No server, no JVM, no Pilot Implementation.

Built with wasm-pack's `web` target: call `init()` once with the module URL, then everything is synchronous. Works in pages, web workers, and bundlers without wasm-specific configuration.

```js
import init, { Session, check, version } from "@sysml/wasm/sysmlv2.js";

await init(new URL("@sysml/wasm/sysmlv2_bg.wasm", import.meta.url));

// Sources cross the boundary as JSON: [{name, text}].
const sources = JSON.stringify([
  { name: "demo.sysml", text: "package Demo { part def Vehicle; part car : Vehicle; }" },
]);

// Diagnostics: [{severity, stage, message, unit, line, col, endLine, endCol, rule?}].
const findings = JSON.parse(check(sources));

// Sessions: navigation, queries, interchange JSON, diagrams.
const session = Session.fromSources(sources);
const car = session.resolve("Demo::car");
console.log(session.metaclass(car));            // "PartUsage"
const uml = session.toPlantuml(JSON.stringify({ view: "tree" }));
const interchange = session.toFullJson(true);

// Lint: the same {findings, summary} document `sysmlv2 lint --format json` emits.
const lint = JSON.parse(session.lint(/* sysmlint.json text, optional */));
```

`session.lint(config)` runs the configurable project-policy rules over the session's user units — `config` is `sysmlint.json` text, omitted for every rule at its default — and returns the report document shared with the CLI's `--format json`: each finding carries `rule`, `severity` (`error` / `warn` / `info` / `hint`), `message`, `unit` / `unitName`, byte offsets and 1-based positions, `element`, `suggest`, and any `fix` (byte-offset edits; `deletes` and `semantic` mark fixes to gate behind explicit consent). `lintRules()` lists the rule inventory with defaults, scopes and options.

## Errors

Input the binding can describe is refused by throwing a string: `check`, `Session.fromSources` and every session method reject malformed JSON, unknown options and unresolvable names that way, so `try`/`catch` around a call gets a message you can show.

A defect in the toolkit is different. It aborts the call with `RuntimeError: unreachable` and leaves the module instance trapped — every later call into it fails too, and a session caught mid-edit may be half-mutated. The panic report (message and location) is written to `console.error` as the instance traps, so the console says what happened even though the thrown value does not. **A host that catches a `RuntimeError` must discard the module instance and `init()` a fresh one**; reusing it, or its sessions, is not safe. Reload the sources into the new instance to carry on.

## The standard library

The package ships the OMG standard library under `stdlib/`. The library is licensed under EPL-2.0, not under this package's Apache-2.0: the package carries that license as `LICENSE-EPL-2.0`, and the upstream copyright notices, source repository and revision in `THIRD-PARTY-NOTICES.md`.

- `sysml-library.json.gz` — the 94 library units as `[{name, text}]` (array order is load order — pass the decompressed text through unchanged).
- `sysml-library.libcache.gz` — a sealed resolution snapshot recorded against exactly that bundle; passing it makes library resolution replay instead of search (several times faster). Stale or corrupt bytes are rejected safely and the build falls back to a cold resolve.
- `sysml-library.prepared.gz` — the library resolved and frozen, keyed by the bundle's content: `PreparedLibrary.fromSnapshot(prepared, bundle, libcache)` decodes it instead of resolving at startup and keeps no syntax trees in memory (about half the memory of `new PreparedLibrary(bundle, libcache)`). A snapshot from another build or another bundle throws; prepare from source then. The snapshot also carries the language server's library symbol table: a worker that hosts a language server decodes with a trailing `keepHostParts` of `true` (`PreparedLibrary.fromSnapshotStream(view, bundle, libcache, true)`), so that `LspServer.withPreparedLibrary` builds its table from it instead of parsing the library; any other worker leaves it out and holds none of it.
- `manifest.json` — toolkit version, unit count, sizes.

Serve the two `.gz` files statically and load them once (cache them — they change only with the toolkit version):

```js
const gunzip = async (resp) =>
  new Response(resp.body.pipeThrough(new DecompressionStream("gzip")));

const bundle = await (await gunzip(await fetch(stdlibBase + "/sysml-library.json.gz"))).text();
const snapshot = new Uint8Array(
  await (await gunzip(await fetch(stdlibBase + "/sysml-library.libcache.gz"))).arrayBuffer()
);

const findings = JSON.parse(check(sources, bundle, snapshot));   // full semantic checks
const session = Session.fromSources(sources);
session.loadLibrarySources(bundle, snapshot);                    // library-aware navigation
```

Without a bundle, `check(sources)` runs parse and structural checks. Supplying a bundle adds referential and semantic checks; this API does not report unused private imports. Its sealed resolution snapshot is distinct from the native CLI’s directory-backed `.prepared` graph cache.

`Session.fromInterchangeJson(json, bundle, snapshot)` accepts the same pair for lifting library-typed interchange payloads (Flexo `{payload, identity}` change records included). Its trailing `flexo` flag, `fromInterchangeJson(json, bundle, snapshot, indent, true)`, and the one after `fromInterchangeJsonWithPreparedLibrary`'s `indent`, read a payload as Flexo MMS returns it: without `owningRelationship` and `owningRelatedElement`, which are then derived from the owners' `ownedRelationship` and `ownedRelatedElement`. Without the flag such a payload is refused. The argument after `flexo`, `unitNames` (a JSON string array), names the lifted units, the i-th name for the i-th document (one name for every document; an empty or repeated name, or a list with more or fewer names than documents, is refused; a document under a name ending `.kerml` is read as KerML and under any other name as SysML, as for a unit of text, and one that cannot be written that way is refused); `explicitIds()` then relates each id the document carried to the id a session over that text under those names gives the element, as `[[derivedId, givenId], …]`, for a host that reads the lifted text again and needs the document's ids back.

For repeated builds in a worker, prepare the final library bundle once and share
its immutable graph. Each session keeps its own resolver state:

```js
import { PreparedLibrary, Session } from "@sysml/wasm/sysmlv2.js";
const library = new PreparedLibrary(bundle, snapshot);
const session = Session.fromSourcesWithPreparedLibrary(sources, library);
// The opt-in canonical graph format (IDS.md): a library prepared under it opens
// canonical sessions; `graphFormat()` on either reads the choice back.
const canonical = PreparedLibrary.withGraphFormat(bundle, snapshot, "canonical");
const canonicalSession = Session.fromSourcesWithPreparedLibrary(sources, canonical);
// `fromSnapshot` and `fromSnapshotStream` decode legacy snapshots; a canonical
// deployment decodes a snapshot written under canonical with
// `PreparedLibrary.fromSnapshotWithGraphFormat(prepared, bundle, libcache, "canonical")`
// (a snapshot of the other format is refused, naming it). `sysmlv2 prepare`
// writes the default (legacy) snapshot.
const findings = JSON.parse(session.check());
library.free(); // the session retains the library through subsequent edits
session.free();
```

Use a new handle when library text or unit order changes. Preparation costs are
paid once per handle, so retain it across builds to amortize them. Existing source
and snapshot APIs remain available. `fromInterchangeJsonWithPreparedLibrary`,
`fromCompactCborWithPreparedLibrary`, and `loadPreparedLibrary` accept the same
handle; attaching a library invalidates existing element handles.

A host that rebuilds its session after every edit starts the next build from the
outcomes the previous one settled on, which a build on a prepared library keeps
once its resolution has run more than one pass and settled (`settledOutcomes()` is
`undefined` otherwise, and after a joint build). The outcomes are a handle of their
own, so the previous session is freed first; a unit that resolves as it did is then
confirmed in one pass, an edited one is carried through as many passes as it takes,
and the session answers as one built cold:

```js
let session = Session.fromSourcesWithPreparedLibrary(sources, library);
let settled = session.settledOutcomes();
// …on each edit:
session.free();
session = settled
  ? Session.fromSourcesSettled(editedSources, library, settled)
  : Session.fromSourcesWithPreparedLibrary(editedSources, library);
settled?.free();
settled = session.settledOutcomes();
```

`LspServer.setNumberFormat(spec)` sets how value hints, hover values and range hints write a rational without a terminating decimal expansion: `exact` (`1/15`, the default), `approx` (`≈0.06666666666666667`), `overline` (`0.06̅`), `parens` (`0.0(6)`) or `unicode` (`¹/₁₅`), then optional `key=value` settings after commas (`digits`, `period`, `mixed`, `slash`, `glyphs`, `fraction-digits`; the command line's `--number-format` documents them). It throws on a spec it cannot read and returns the refresh requests to relay. `Session.verify` takes the same spec as its `numberFormat` option for each range's `rangeApprox`; `range` stays exact.

`LspServer.setValueHintUnits(mode)` sets which units value hints, range hints, a violated verdict's code lens and hover values show quantities in. `si`, the default, shows the evaluator's units: a bracket's unit, kept through sums and scaling, and SI units for a product, quotient or power, so `10 ['in'] / (2 [s])` shows `0.127 [m/s]`. `asWritten` shows each value in the units it was written in where they cover its dimensions, so the same value shows `5 [in/s]` (the rules are under the language server in the command-line guide). Hover shows the other reading alongside when the two differ. It throws on any other mode and returns the refresh requests to relay.

`setValueUnits(mode)` makes the same choice for the rest of the module, `si` by default: the `{value, unit}` answers of `Session.query`, `Session.evaluate` and `Session.viewInfo`, and the default of the `valueUnits` option that `toGraph`, `toPlantuml` (the `= value` on compartment rows) and `Session.verify` (each range's `unit`, `range` and `rangeApprox`, and the bound values in `bindings` and `detail`) take. A request's own `valueUnits` wins. `valueUnits()` reads the choice back. It is module-wide, like `setUnitSpellingExpansion`, so a host sets it once per module at startup and on a settings change, and a language server keeps its own `setValueHintUnits`. Results cached under the old choice are the host's to drop. It throws on any other mode.

`LspServer.withPreparedLibrary(library)` builds the language server on such a handle. A session reuses the library's prepared resolution, where `LspServer.withLibrary(bundle, snapshot)` re-parses the library's sources and rebuilds its graph for every session; a workspace that may change what the library's own names resolve to still has the library resolved together with it: a root name the library looked up and missed replays the resolution recorded in the handle's snapshot (or recorded while preparing, when the snapshot is unusable), a root filter keeps that recording's element identities but resolves the library's references again, and a root declaration named like a library package resolves the library from scratch.

## Running the command-line module

The package ships the toolkit's command line as a `wasm32-wasip1` module under `cli/`, version-locked to the kernel module beside it. It reserves a 16 MiB stack, because the parser's recursion bounds are sized to report a finding on deep input rather than exhaust the stack, and that reservation is the module's declared initial memory.

Run it under **Node 24 or newer**. Node 22 on x86_64 faults inside its own WASI host on a module this shape: over 40 runs of one artifact, 6 ended in a segmentation fault of the node process — not a trap the module can raise, since it imports no means of raising a signal. The rate follows the declared initial memory, and Node 20 and 24 on the same architecture, and Node 22 on arm64, were clean over the same count. The kernel module (`sysmlv2_bg.wasm`), which reserves no such stack, is unaffected.

## Building from source

`node crates/sysmlv2-wasm/npm/build.mjs` (needs wasm-pack, both the `wasm32-unknown-unknown` and `wasm32-wasip1` targets, node ≥ 18 to build and ≥ 24 to run the smokes, and the SysML-v2-Release submodule for the stdlib). Output: `npm/pkg/` (the package) and `npm/dist/sysml-wasm-<version>.tgz`. The release workflow attaches the tarball to tagged releases and lists its digest in the release's `SHA256SUMS`. It also attempts registry publishing of `@sysml/wasm` on tag/manual runs when `NPM_TOKEN` is configured; otherwise that step is skipped. A local build does not publish.

[sysmlv2]: https://github.com/Open-MBEE/sysml-toolkit

### Reference spelling

`session.qualifiedName(element)` is the specification's derived qualified name:
a reserved word used as a name stays bare (`part::view` for `part 'view';`
inside `package 'part'`), which is also what the normative library ids hash. That
string does not parse as a reference. `session.referenceSpelling(element)` and
the free `spellReference(qualifiedName, dialect?)` quote such segments
(`'part'::'view'`) — omit `dialect` for text that must parse in either dialect,
or pass `"sysml"` / `"kerml"` for a known unit — so use them, not
`qualifiedName`, to generate `import` and `expose` targets.

### Lookup by interchange ID

`session.elementById(id)` returns the same kind of generation-checked handle as
`session.resolve(qualifiedName)`, including for anonymous elements emitted by
`toGraph`. It returns `undefined` for malformed or missing UUIDs. Qualified names
remain absent for genuinely anonymous elements; IDs are not display names.
Library elements can be inspected by ID but remain read-only. Reacquire handles
after an edit or library reload; IDs refer to the current model state and can
change when an element's ownership path changes.

### Find usages

`session.references(selector)` answers where an element is used: its declaration
site and every reference in the session's units that resolves to it, as JSON
`{declaration, references}`. The selector is a qualified name or
`{"elementId": id}`. Each site is `{unit, line, col, endLine, endCol}` — the
unit's name, 1-based lines, and columns counted in UTF-16 code units, so an
editor can place a cursor on it — and a reference adds `kind`, the property it
feeds (`type`, `superclassifier`, `importedMembership`, …), and `owner`, the
`{id, qualifiedName}` of the nearest enclosing element that has a qualified
name (`w` for `part w : Wheel;`, the package an import sits in, the feature
whose value names it, the first named element around a reference written on
something nameless; `null` when nothing around it has one, as at the top level
of a unit or inside a nameless element there). A reference's range covers the
segment that names the element (`Wheel` in `Defs::Wheel`).

A library element's declaration names its unit `sysmlv2-lib:/` and the unit's
name percent-encoded as a uri path (`sysmlv2-lib:/Mini%20Lib/MiniLib.sysml`),
the same uri the language server's definitions and references use, so the
host's read-only library documents serve it. A library's own references are
not recorded, so its elements' sites are the model's references to them.
`declaration.site` is `"name"` when the range is the declared name and
`"extent"` when the element declares no name (a nameless redefinition such as
`part :>> chassis { … }`) and the range is its whole member declaration:
somewhere to open, not a range to rename at. `declaration` is `null` only for
an element with no recorded source. Nothing is written; handles stay valid.
