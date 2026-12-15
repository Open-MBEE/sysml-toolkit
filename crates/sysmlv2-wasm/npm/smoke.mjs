// End-to-end smoke of the built wasm module under node, against
// the real standard-library bundle + snapshot. Run build.mjs
// first (pkg-node/ + pkg/stdlib/ must exist).
//
//   node crates/sysmlv2-wasm/npm/smoke.mjs

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";
import assert from "node:assert/strict";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const { LspServer, PreparedLibrary, Session, check, version } = require(
  join(here, "pkg-node", "sysmlv2.js"),
);

console.log(`sysmlv2-wasm ${version()}`);

// Parse error -> positioned finding.
const bad = JSON.parse(check(JSON.stringify([{ name: "bad.sysml", text: "part def {" }])));
assert.equal(bad[0].severity, "error");
assert.equal(bad[0].stage, "parse");
assert.equal(bad[0].unit, "bad.sysml");
assert.ok(bad[0].line >= 1);

// Exercise the linked module's real stack and conversion paths, rather
// than relying only on native threads with an equivalent reservation.
const chainSource = "attribute sum = " + Array(1025).fill("1").join(" + ") + ";";
const chainSession = Session.fromSources(JSON.stringify([{ name: "chain.sysml", text: chainSource }]));
for (const payload of [chainSession.toCompactJson(), chainSession.toFullJson(true)]) {
  const lifted = Session.fromInterchangeJson(payload);
  assert.equal(lifted.query("sum"), "1025", "every operand survives lifting");
  lifted.free();
}
chainSession.free();
const deepIf = JSON.parse(check(JSON.stringify([{ name: "deep.sysml",
  text: "action a { " + "if true {} else ".repeat(1000) + "{} }" }])));
assert.ok(deepIf.some(d => d.message.includes("nesting is too deep")), "else-if depth is diagnosed without trapping");

// Session -> diagram.
const model = JSON.stringify([
  {
    name: "flashlight.sysml",
    text: "package Flashlight { part def Body; part flashlight { part body : Body; } }",
  },
]);
const session = Session.fromSources(model);
// Numbers cross exactly: a terminating decimal is a JSON number, any
// other rational an explicit fraction with a double approximation.
assert.equal(JSON.parse(session.query("0.1 + 0.2")), 0.3);
assert.equal(session.query("0.1 + 0.2 == 0.3"), "true");
assert.deepEqual(JSON.parse(session.query("1 / 3")), { "@rational": "1/3", approx: 1 / 3 });
assert.equal(JSON.parse(session.query("2 ** 200"))["@rational"], `${2n ** 200n}/1`);
const uml = session.toPlantuml(JSON.stringify({ view: "tree" }));
assert.ok(uml.startsWith("@startuml"), "PlantUML emission");

// Find usages: the declaration and the typing that names it, in editor positions.
const usages = JSON.parse(session.references("Flashlight::Body"));
assert.deepEqual(usages.declaration, { unit: "flashlight.sysml", line: 1, col: 31, endLine: 1, endCol: 35, site: "name" });
assert.deepEqual(usages.references.map(r => [r.col, r.kind, r.owner.qualifiedName]), [[67, "type", "Flashlight::flashlight::body"]]);
assert.throws(() => session.references("Flashlight::Nope"), /element not found/);

// Interchange round-trip.
const back = Session.fromInterchangeJson(session.toFullJson(true));
assert.ok(back.resolve("Flashlight::flashlight::body"), "round-trip resolve");

// Flexo MMS returns change records without the ownership back-references:
// refused as they are, read with the trailing `flexo` flag.
const records = JSON.stringify(JSON.parse(session.toCompactJson()).map(e => {
  const { owningRelationship, owningRelatedElement, ...payload } = e;
  return { payload, identity: { "@id": e["@id"] } };
}));
assert.throws(() => Session.fromInterchangeJson(records), /omits the inverse ownership ends/);
const fromFlexo = Session.fromInterchangeJson(records, undefined, undefined, undefined, true);
assert.equal(fromFlexo.units(), Session.fromInterchangeJson(session.toCompactJson()).units());

// A document under ids of its own, lifted under a unit name of the host's
// choosing: it keeps its ids, and each is related to the id a session over
// the lifted text gives the element.
const own = JSON.parse(session.toCompactJson());
let foreign = JSON.stringify(own);
own.forEach((e, k) => { foreign = foreign.replaceAll(e["@id"], k.toString(16).padStart(8, "0") + e["@id"].slice(8)); });
const underUnitNames = Session.fromInterchangeJson(foreign, undefined, undefined, undefined, undefined, JSON.stringify(["torch.sysml"]));
const [unit] = JSON.parse(underUnitNames.units());
assert.equal(unit.name, "torch.sysml");
const textIds = new Set(JSON.parse(Session.fromSources(JSON.stringify([{ name: unit.name, text: unit.text }])).toCompactJson()).map(e => e["@id"]));
const pairs = JSON.parse(underUnitNames.explicitIds());
assert.equal(pairs.length, own.length, "every element of the document is related");
assert.ok(pairs.every(([derived]) => textIds.has(derived)), "to an element of the text");
assert.equal(session.explicitIds(), "[]", "a session over text has none");
assert.throws(() => Session.fromInterchangeJson(foreign, undefined, undefined, undefined, undefined, JSON.stringify(["a.sysml", "a.sysml"])), /name 1 repeats/);
assert.throws(() => Session.fromInterchangeJson(foreign, undefined, undefined, undefined, undefined, JSON.stringify(["a.sysml", "b.sysml"])), /2 name\(s\) for 1 document\(s\)/);

// Anonymous graph nodes have IDs, but deliberately have no qualified name.
const anonymous = Session.fromSources(JSON.stringify([{ name: "anonymous.sysml", text:
  "package P { action a; action b; succession first a then b; constraint { true } }" }]));
const graph = JSON.parse(anonymous.toGraph(JSON.stringify({ view: "tree" })));
assert.equal(typeof anonymous.elementById, "function", "ID lookup is exposed to JavaScript");
for (const kind of ["ConstraintUsage", "SuccessionAsUsage"]) {
  const node = graph.nodes.find(n => n.metaclass === kind);
  assert.ok(node && !node.qname, kind + " is anonymous");
  const element = anonymous.elementById(node.id);
  assert.ok(element, kind + " is reachable by graph ID");
  assert.equal(anonymous.metaclass(element), kind);
  assert.equal(anonymous.qualifiedName(element), undefined);
  assert.ok(anonymous.declarationSite(element));
}
assert.equal(anonymous.elementById("not-an-id"), undefined);
assert.equal(anonymous.elementById("00000000-0000-0000-0000-000000000000"), undefined);

// Batch reads across the boundary: the outline with no options, rows for
// many ids in one call, and a summary request answered with the full graph.
const outline = JSON.parse(session.outline());
assert.deepEqual(outline.outline.map(n => [n.name, n.metaclass]), [["Flashlight", "Package"]]);
assert.deepEqual(outline.shape.nodes.map(n => [n.qualifiedName, n.owner]), [
  ["Flashlight", -1], ["Flashlight::Body", 0], ["Flashlight::flashlight", 0], ["Flashlight::flashlight::body", 2],
]);
assert.equal(outline.shape.truncated, false);
const bodyId = outline.shape.nodes[3].id;
const rows = JSON.parse(session.rows(JSON.stringify([bodyId, "not-an-id"]), JSON.stringify(["qualifiedName", "metaclass", "owner", "property:isComposite", "property:nope"])));
assert.equal(rows.length, 2);
assert.equal(rows[0].qualifiedName, "Flashlight::flashlight::body");
assert.equal(rows[0].metaclass, "PartUsage");
assert.equal(rows[0].owner, outline.shape.nodes[2].id);
assert.equal(rows[0]["property:isComposite"], true);
assert.ok(rows[0].errors["property:nope"], "a failed read is reported, not thrown");
assert.equal(rows[1], null);
assert.throws(() => session.rows("[]", JSON.stringify(["nope"])), /unknown row field/);
// The ownership tree: the model layer's walk as JSON and as text, rooted
// by a qualified name or an element id, or at every top-level element.
const tree = JSON.parse(session.tree(JSON.stringify({ root: "Flashlight::flashlight" })));
assert.equal(tree[0].qualifiedName, "Flashlight::flashlight");
assert.deepEqual(tree[0].relationships.map(r => [r.metaclass, r.children[0].name]), [["FeatureMembership", "body"]]);
assert.equal(tree[0].relationships[0].children[0].relationships[0].references[0].target.qualifiedName, "Flashlight::Body");
const flashlightPart = session.resolve("Flashlight::flashlight");
const flashlightText = session.treeText(JSON.stringify({ root: "Flashlight::flashlight" }));
assert.equal(session.treeText(JSON.stringify({ root: { elementId: session.elementId(flashlightPart) } })), flashlightText);
assert.ok(flashlightText.startsWith("Flashlight::flashlight [PartUsage]\n└─ FeatureMembership\n"), flashlightText);
assert.ok(session.treeText().startsWith("Flashlight [Package]\n"), "no root: every top-level element");
assert.equal(JSON.parse(session.tree(JSON.stringify({ depth: 0 })))[0].truncated, true);
assert.throws(() => session.tree(JSON.stringify({ nope: 1 })), /bad options/);
assert.throws(() => session.tree(JSON.stringify({ root: "Flashlight::Nope" })), /element not found/);
const fullGraph = session.toGraph(JSON.stringify({ view: "tree" }));
const within = JSON.parse(session.toGraph(JSON.stringify({ view: "tree", summary: { open: [], fullWithin: 1000 } })));
assert.equal(within.full, true);
assert.equal(within.summary, undefined);
delete within.full;
assert.deepEqual(within, JSON.parse(fullGraph), "within the budget the reply is the full graph");
const above = JSON.parse(session.toGraph(JSON.stringify({ view: "tree", summary: { open: [], fullWithin: 0 } })));
assert.equal(above.full, undefined);
assert.ok(above.summary, "above the budget the reply is the summary");

// Real standard library: bundle + sealed snapshot. The library-typed
// source below only checks clean when stdlib resolution works, and the
// snapshot must make the warm build decisively faster than the cold one
// (replay engaged — this is the point of the snapshot, so it is asserted, not
// just printed).
const stdlibDir = join(here, "pkg", "stdlib");
const bundle = gunzipSync(readFileSync(join(stdlibDir, "sysml-library.json.gz"))).toString();
const snapshot = new Uint8Array(gunzipSync(readFileSync(join(stdlibDir, "sysml-library.libcache.gz"))));
const user = JSON.stringify([
  {
    name: "demo.sysml",
    text: `package Demo {
      private import ScalarValues::*;
      part def Vehicle { attribute mass : Real = 1500.0; }
      part car : Vehicle;
    }`,
  },
]);
// One timing is at the mercy of whatever else the machine is doing, and
// the ratio is only about two to one, so a pair that misses the bar is
// timed again, up to three pairs in all: replay that is not engaged
// misses every time.
let coldMs, warmMs;
for (let round = 0; round < 3; round++) {
  const t0 = performance.now();
  const cold = JSON.parse(check(user, bundle));
  const t1 = performance.now();
  const warm = JSON.parse(check(user, bundle, snapshot));
  const t2 = performance.now();
  assert.deepEqual(cold, [], `cold check clean, got ${JSON.stringify(cold)}`);
  assert.deepEqual(warm, [], `warm check clean, got ${JSON.stringify(warm)}`);
  coldMs = t1 - t0;
  warmMs = t2 - t1;
  console.log(`stdlib check: cold ${coldMs.toFixed(0)} ms, warm (snapshot) ${warmMs.toFixed(0)} ms`);
  if (warmMs * 1.5 < coldMs) break;
}
assert.ok(
  warmMs * 1.5 < coldMs,
  `snapshot replay must be decisively faster (cold ${coldMs.toFixed(0)} ms, warm ${warmMs.toFixed(0)} ms)`
);

// Library-aware session navigation over the bundle.
const s2 = Session.fromSources(user);
s2.loadLibrarySources(bundle, snapshot);
const real = s2.resolve("ScalarValues::Real");
assert.ok(real, "stdlib element resolves");
assert.ok(s2.isLibraryElement(real));

// A session started from the outcomes the previous build settled on answers
// as a cold one — over the same units and after an edit — and the outcomes
// outlive the session that produced them, so the host frees it first.
const settledLibrary = new PreparedLibrary(bundle, snapshot);
const workspace = (carName) => JSON.stringify([
  {
    name: "defs.sysml",
    text: `package VehicleDefs {
      private import ISQ::*;
      part def Vehicle { attribute mass : MassValue; part engine : Engine; }
      part def Engine { attribute power : PowerValue; port fuelIn : FuelPort; }
      port def FuelPort { in item fuel : Fuel; }
      item def Fuel;
      calc def KineticEnergy { in m : MassValue; in v : SpeedValue; return : EnergyValue = 0.5 * m * v ** 2; }
    }`,
  },
  {
    name: "usage.sysml",
    text: `package VehicleUsage {
      private import VehicleDefs::*;
      private import ISQ::*;
      private import SI::*;
      part ${carName} : Vehicle {
        attribute :>> mass = 1500 [kg];
        part :>> engine { attribute :>> power = 150000 [W]; }
      }
      part tank { port fuelOut : ~FuelPort; }
      connect tank.fuelOut to ${carName}.engine.fuelIn;
      attribute ke : EnergyValue = KineticEnergy(${carName}.mass, 30 [m/s]);
    }`,
  },
  {
    name: "views.sysml",
    text: `package VehicleViews {
      private import VehicleUsage::*;
      private import Views::*;
      view def PartTree;
      view carTree : PartTree { expose car::**; render asTreeDiagram; }
    }`,
  },
]);
const answerOf = (session) => session.toFullJson(true) + "\n" + session.check() + "\n" + session.unresolvedCount();
const previous = Session.fromSourcesWithPreparedLibrary(workspace("car"), settledLibrary);
const previousAnswer = answerOf(previous);
const settled = previous.settledOutcomes();
assert.ok(settled, "a build on the prepared library keeps the outcomes it settled on");
assert.equal(settled.unitCount(), 3);
previous.free();
const t3 = performance.now();
const sameSeeded = Session.fromSourcesSettled(workspace("car"), settledLibrary, settled);
const sameSeededMs = performance.now() - t3;
assert.equal(answerOf(sameSeeded), previousAnswer, "the same units again");
sameSeeded.free();
const t4 = performance.now();
const editedCold = Session.fromSourcesWithPreparedLibrary(workspace("truck"), settledLibrary);
const editedColdMs = performance.now() - t4;
const t5 = performance.now();
const editedSeeded = Session.fromSourcesSettled(workspace("truck"), settledLibrary, settled);
const editedSeededMs = performance.now() - t5;
assert.equal(answerOf(editedSeeded), answerOf(editedCold), "after a rename that unresolves another unit's references");
assert.ok(JSON.parse(editedSeeded.check()).length > 0, "the rename leaves findings");
settled.free();
editedCold.free();
editedSeeded.free();
settledLibrary.free();
console.log(`settled start: same units ${sameSeededMs.toFixed(1)} ms; after an edit cold ${editedColdMs.toFixed(1)} ms, seeded ${editedSeededMs.toFixed(1)} ms`);

// Shared graph preparation preserves results, including after the host releases
// its handle. Each session keeps its own reference and resolver state.
const prepared = new PreparedLibrary(bundle, snapshot);
const shared = Session.fromSourcesWithPreparedLibrary(user, prepared);
const sibling = Session.fromSourcesWithPreparedLibrary(user, prepared);
assert.equal(shared.toCompactJson(), s2.toCompactJson());
assert.equal(shared.toFullJson(true), s2.toFullJson(true));
assert.equal(shared.check(), s2.check());
const liftedShared = Session.fromInterchangeJsonWithPreparedLibrary(shared.toCompactJson(), prepared);
assert.deepEqual(JSON.parse(liftedShared.check()), []);
liftedShared.free();
prepared.free();

// The prepared snapshot decodes for the package's own bundle, equals the
// source-prepared graph, and is refused for any other bundle.
const preparedBytes = new Uint8Array(gunzipSync(readFileSync(join(stdlibDir, "sysml-library.prepared.gz"))));
const tDecoded = performance.now();
const decoded = PreparedLibrary.fromSnapshot(preparedBytes, bundle, snapshot);
console.log(`stdlib prepared snapshot: decoded in ${(performance.now() - tDecoded).toFixed(0)} ms`);
const overDecoded = Session.fromSourcesWithPreparedLibrary(user, decoded);
assert.equal(overDecoded.toCompactJson(), shared.toCompactJson());
assert.equal(overDecoded.check(), shared.check());
overDecoded.free();
decoded.free();
// ... and streamed from the host's buffer, one window at a time.
const tStreamed = performance.now();
const streamed = PreparedLibrary.fromSnapshotStream(preparedBytes, bundle, snapshot);
console.log(`stdlib prepared snapshot: streamed in ${(performance.now() - tStreamed).toFixed(0)} ms`);
const overStreamed = Session.fromSourcesWithPreparedLibrary(user, streamed);
assert.equal(overStreamed.toCompactJson(), shared.toCompactJson());
overStreamed.free();
streamed.free();
const flipped = new Uint8Array(preparedBytes);
flipped[flipped.length - 1] ^= 0xff;
assert.throws(() => PreparedLibrary.fromSnapshotStream(flipped, bundle, snapshot), "a corrupt snapshot is refused after the decode");
assert.throws(
  () => PreparedLibrary.fromSnapshot(preparedBytes, JSON.stringify([...JSON.parse(bundle), { name: "x.sysml", text: "package X;" }]), snapshot),
  /another toolkit build or from other library units/,
  "a snapshot of other units is refused"
);
shared.edit(JSON.stringify([{ op: "rename", target: "Demo::car", newName: "vehicle" }]));
const edited = shared.resolve("Demo::vehicle");
assert.ok(edited);
edited.free();
assert.equal(sibling.toCompactJson(), s2.toCompactJson());
assert.deepEqual(JSON.parse(shared.check()), []);
shared.free();
sibling.free();

// Number formats: the language server's setter reads a spec and refuses
// a bad one by name; verify's display ranges follow its own option while
// the exact range stays exact.
const named = (re) => (err) => re.test(String(err));
const lsp = new LspServer();
assert.deepEqual(lsp.setNumberFormat("parens"), []);
assert.throws(() => lsp.setNumberFormat("overline,width=3"), named(/unknown setting `width`/));
lsp.free();
const ranged = Session.fromSources(JSON.stringify([{
  name: "r.sysml",
  text: "package R { attribute x[1]; assert constraint lo { x >= 0 } assert constraint hi { 3 * x <= 1 } }",
}]));
const rangeOf = (opts) => JSON.parse(ranged.verify(opts)).ranges.find((r) => r.feature === "x");
assert.equal(rangeOf(JSON.stringify({ numberFormat: "unicode" })).rangeApprox, "[0, ¹/₃]");
assert.equal(rangeOf(JSON.stringify({ numberFormat: "unicode" })).range, "[0, 1/3]");
assert.equal(rangeOf(null).rangeApprox, "[0, 1/3]");
assert.equal(rangeOf(JSON.stringify({ numberFormat: "approx" })).rangeApprox, "[0, ≈0.3333333333333333]");
assert.throws(() => ranged.verify(JSON.stringify({ numberFormat: "decimal" })), named(/numberFormat/));
ranged.free();

console.log("smoke: ok");
