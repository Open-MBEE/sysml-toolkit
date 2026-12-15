//! Python binding for the sysmlv2 stack: a thin,
//! generation-guarded mirror of `sysmlv2_transform::Session` +
//! `EditBuilder`. No Python-side model mirror — every call hits the
//! Rust session, so the workspace gates (round-trip, semantic identity,
//! splice minimality) apply identically.
//!
//! Handle discipline: `Element` and `Reference` handles are minted
//! against one committed state of a session (a *generation*). A
//! successful commit bumps the generation and invalidates outstanding
//! handles — using one afterwards raises `ValueError` instead of
//! silently denoting the wrong element.
//!
//! Thread discipline: every call parses on the interpreter's own thread,
//! which this binding does not create and cannot resize. The parser
//! bounds how deeply input may nest, and that bound assumes a stack of
//! `sysmlv2_parser::parser::MAX_NESTING_STACK_BYTES`; below it, input
//! the parser accepts overflows the stack, which ends the interpreter
//! outright rather than raising. The toolkit's own entry points reserve
//! that stack for themselves; a caller who may open deeply nested
//! sources does the same by raising `threading.stack_size` and calling
//! from a thread of its own (`SDK.md` shows it).

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyException, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyDict, PyList, PyTuple, PyType};

use sysmlv2_model::eval::Value as EvalValue;
use sysmlv2_model::json::{ElementRef, RefSite};
use sysmlv2_syntax::parser::parse_expression;
use sysmlv2_transform::Session as TSession;

pyo3::create_exception!(
    sysmlv2,
    Error,
    PyException,
    "Base class of every exception this package raises, so `except sysmlv2.Error` catches all of them and nothing else."
);

/// Build a subclass of [`Error`] that also derives from one of the
/// interpreter's own exceptions, so a caller's existing `except` clause
/// keeps working while `except sysmlv2.Error` starts to. Two bases are
/// what a class statement expresses and what the type constructor takes;
/// a statically declared exception carries only one, which is why these
/// are built here rather than declared.
fn derived_class<'py>(
    py: Python<'py>,
    name: &str,
    builtin: &Bound<'py, PyType>,
    doc: &str,
) -> PyResult<Py<PyType>> {
    let namespace = PyDict::new(py);
    namespace.set_item("__module__", "sysmlv2")?;
    namespace.set_item("__doc__", doc)?;
    let bases = PyTuple::new(py, [py.get_type::<Error>(), builtin.clone()])?;
    Ok(py
        .get_type::<PyType>()
        .call1((name, bases, namespace))?
        .cast_into::<PyType>()?
        .unbind())
}

/// `sysmlv2.RefusedError`, built on first use: a refusal is recognizable
/// as this package's and is still caught by the `except ValueError` the
/// binding has always documented.
static REFUSED: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn refused_class(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    let cls = REFUSED.get_or_try_init(py, || {
        derived_class(
            py,
            "RefusedError",
            &py.get_type::<PyValueError>(),
            "The toolkit declined the operation: an argument it cannot use, \
             a handle minted against a superseded session state, or an edit \
             whose commit would change what an untouched reference denotes.",
        )
    })?;
    Ok(cls.bind(py).clone())
}

/// `sysmlv2.FailedError`, built on first use. Operations that could not
/// be carried out raised `RuntimeError` before this package had an
/// exception of its own, so that base is kept: `except RuntimeError`
/// around a session call still catches what it used to.
static FAILED: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn failed_class(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    let cls = FAILED.get_or_try_init(py, || {
        derived_class(
            py,
            "FailedError",
            &py.get_type::<PyRuntimeError>(),
            "The toolkit could not carry the operation out: a source it \
             could not read, a model it could not build, or an expression \
             it could not evaluate.",
        )
    })?;
    Ok(cls.bind(py).clone())
}

/// The toolkit declined the request: `sysmlv2.RefusedError`.
fn refused<E: std::fmt::Display>(e: E) -> PyErr {
    let message = e.to_string();
    Python::attach(|py| match refused_class(py) {
        Ok(cls) => PyErr::from_type(cls, message),
        // The class could not be built, which is itself the failure.
        Err(err) => err,
    })
}

/// The toolkit could not carry the request out: `sysmlv2.FailedError`.
fn failed<E: std::fmt::Display>(e: E) -> PyErr {
    let message = e.to_string();
    Python::attach(|py| match failed_class(py) {
        Ok(cls) => PyErr::from_type(cls, message),
        // The class could not be built, which is itself the failure.
        Err(err) => err,
    })
}

/// An opaque handle to one element of a session's resolved model.
#[pyclass(frozen, from_py_object)]
#[derive(Clone)]
struct Element {
    e: ElementRef,
    gen: u64,
}

#[pymethods]
impl Element {
    fn __repr__(&self) -> String {
        format!("<Element {:?} gen {}>", self.e, self.gen)
    }

    fn __eq__(&self, other: &Element) -> bool {
        self.e == other.e && self.gen == other.gen
    }

    fn __hash__(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        (self.e, self.gen).hash(&mut h);
        h.finish()
    }
}

/// Where an ownership tree starts (`Session.tree_json`, `tree_text`):
/// an element handle, or a qualified name the session resolves.
#[derive(FromPyObject)]
enum TreeRoot {
    Handle(Element),
    Name(String),
}

/// A derived-property target outside the model (see `Session.derived`):
/// an element of an unloaded library or a foreign payload by its
/// interchange id, or a reference that never resolved by its spelling.
#[pyclass(frozen, get_all, from_py_object)]
#[derive(Clone)]
struct OutsideReference {
    id: Option<String>,
    spelling: Option<String>,
}

#[pymethods]
impl OutsideReference {
    fn __repr__(&self) -> String {
        match (&self.id, &self.spelling) {
            (Some(id), _) => format!("<OutsideReference id={id}>"),
            (None, Some(s)) => format!("<OutsideReference unresolved={s:?}>"),
            _ => "<OutsideReference>".to_string(),
        }
    }
}

fn fidelity_name(f: sysmlv2_model::json::Derives) -> &'static str {
    use sysmlv2_model::json::Derives;
    match f {
        Derives::NotDeclared => "not-declared",
        Derives::NotComputed => "not-computed",
        Derives::Passthrough => "passthrough",
        Derives::Exact => "exact",
    }
}

fn closure_policy_name(p: sysmlv2_model::json::ClosurePolicy) -> &'static str {
    use sysmlv2_model::json::ClosurePolicy;
    match p {
        ClosurePolicy::Passthrough => "passthrough",
        ClosurePolicy::Closure {
            include_implied: false,
        } => "closure",
        ClosurePolicy::Closure {
            include_implied: true,
        } => "closure-implied",
    }
}

fn parse_closure_policy(name: &str) -> PyResult<sysmlv2_model::json::ClosurePolicy> {
    use sysmlv2_model::json::ClosurePolicy;
    Ok(match name {
        "passthrough" => ClosurePolicy::Passthrough,
        "closure" => ClosurePolicy::Closure {
            include_implied: false,
        },
        "closure-implied" => ClosurePolicy::Closure {
            include_implied: true,
        },
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown closure policy {other:?}: passthrough, closure or closure-implied"
            )));
        }
    })
}

/// One resolved reference site (see `Session.references`).
#[pyclass(frozen, from_py_object)]
#[derive(Clone)]
struct Reference {
    site: RefSite,
    gen: u64,
}

#[pymethods]
impl Reference {
    /// Model unit index the reference was written in.
    #[getter]
    fn unit(&self) -> usize {
        self.site.unit
    }

    /// The serialized property the resolution feeds (`type`,
    /// `redefinedFeature`, `qualifier`, …).
    #[getter]
    fn kind(&self) -> &str {
        &self.site.kind
    }

    /// Byte range of the whole qualified name in the unit's source.
    #[getter]
    fn span(&self) -> (u32, u32) {
        (self.site.span.start, self.site.span.end)
    }

    /// Byte range of the segment that names the target.
    #[getter]
    fn name_span(&self) -> (u32, u32) {
        (self.site.name_span.start, self.site.name_span.end)
    }

    /// The element the reference denotes.
    #[getter]
    fn target(&self) -> Element {
        Element {
            e: self.site.target,
            gen: self.gen,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "<Reference kind={} unit={} at {}..{}>",
            self.site.kind, self.site.unit, self.site.name_span.start, self.site.name_span.end
        )
    }
}

/// One committed batch's outcome.
#[pyclass(frozen)]
struct CommitReport {
    /// `(old id, new id)` for elements whose interchange id moved.
    #[pyo3(get)]
    id_map: Vec<(String, String)>,
    /// Non-fatal observations.
    #[pyo3(get)]
    findings: Vec<String>,
}

#[pymethods]
impl CommitReport {
    fn __repr__(&self) -> String {
        format!(
            "<CommitReport {} id move(s), {} finding(s)>",
            self.id_map.len(),
            self.findings.len()
        )
    }
}

enum Op {
    Rename(ElementRef, String),
    SetFeatureValue(ElementRef, String),
    InsertMember(ElementRef, String),
    InsertTopLevel(String, String),
    Remove(ElementRef),
    Retarget(RefSite, ElementRef),
    ExtractDefinition(ElementRef, Option<String>),
    InlineDefinition(ElementRef),
}

/// An edit batch recorded against one session generation; apply it with
/// `Session.commit`.
#[pyclass]
struct EditBatch {
    ops: Vec<Op>,
    gen: u64,
}

#[pymethods]
impl EditBatch {
    /// Rename `e`; every reference site written with its name respells.
    fn rename(&mut self, e: &Element, new_name: &str) -> PyResult<()> {
        self.guard(e.gen)?;
        self.ops.push(Op::Rename(e.e, new_name.to_string()));
        Ok(())
    }

    /// Replace `e`'s `= …` value (or add one to a `;`-terminated
    /// declaration).
    fn set_feature_value(&mut self, e: &Element, expr: &str) -> PyResult<()> {
        self.guard(e.gen)?;
        self.ops.push(Op::SetFeatureValue(e.e, expr.to_string()));
        Ok(())
    }

    /// Insert `text` as the last member of `owner`'s body: before the
    /// result expression a calculation, constraint or case body ends
    /// with, and a subject before the first parameter.
    fn insert_member(&mut self, owner: &Element, text: &str) -> PyResult<()> {
        self.guard(owner.gen)?;
        self.ops.push(Op::InsertMember(owner.e, text.to_string()));
        Ok(())
    }

    /// Append `text` as a top-level member of the named unit.
    fn insert_top_level(&mut self, unit_name: &str, text: &str) {
        self.ops
            .push(Op::InsertTopLevel(unit_name.to_string(), text.to_string()));
    }

    /// Remove the member declaration that created `e`.
    fn remove(&mut self, e: &Element) -> PyResult<()> {
        self.guard(e.gen)?;
        self.ops.push(Op::Remove(e.e));
        Ok(())
    }

    /// Respell one reference site to denote `to`.
    fn retarget(&mut self, site: &Reference, to: &Element) -> PyResult<()> {
        self.guard(site.gen)?;
        self.guard(to.gen)?;
        self.ops.push(Op::Retarget(site.site.clone(), to.e));
        Ok(())
    }

    /// Extract `usage`'s inline body into a new definition typed back
    /// onto the usage. `name=None` synthesizes
    /// UpperCamel from the usage's declared name. The commit verifies
    /// every carried reference at its new home and rolls back on any
    /// structural change beyond the owned→inherited move.
    #[pyo3(signature = (usage, name = None))]
    fn extract_definition(&mut self, usage: &Element, name: Option<&str>) -> PyResult<()> {
        self.guard(usage.gen)?;
        self.ops
            .push(Op::ExtractDefinition(usage.e, name.map(str::to_string)));
        Ok(())
    }

    /// Inline `definition`'s body into its sole typed usage and delete
    /// it. Inlining a definition just produced by
    /// `extract_definition` restores the original text byte-for-byte.
    /// Imports the deletion leaves unused surface as report findings.
    fn inline_definition(&mut self, definition: &Element) -> PyResult<()> {
        self.guard(definition.gen)?;
        self.ops.push(Op::InlineDefinition(definition.e));
        Ok(())
    }

    fn __len__(&self) -> usize {
        self.ops.len()
    }
}

impl EditBatch {
    fn guard(&self, gen: u64) -> PyResult<()> {
        if gen != self.gen {
            return Err(refused(
                "stale handle: it belongs to a different session state",
            ));
        }
        Ok(())
    }
}

/// A set of model sources (text files or interchange JSON) with their
/// resolved model. All navigation, querying, and editing goes through
/// the session; a successful `commit` re-resolves and bumps the handle
/// generation. Unsendable: a session lives on the thread that created
/// it (the model's library-cache slot is not thread-safe).
#[pyclass(unsendable)]
struct Session {
    inner: TSession,
    gen: u64,
}

impl Session {
    fn mint(&self, e: ElementRef) -> Element {
        Element { e, gen: self.gen }
    }

    fn guard(&self, gen: u64) -> PyResult<()> {
        if gen != self.gen {
            return Err(refused(
                "stale handle: the session was edited since it was minted \
                 (re-resolve after commit)",
            ));
        }
        Ok(())
    }

    /// The nodes of the ownership tree under `root` (see `tree_json`).
    fn tree_nodes(
        &mut self,
        root: Option<TreeRoot>,
        depth: Option<usize>,
        references: bool,
        implied: bool,
        ids: bool,
    ) -> PyResult<Vec<sysmlv2_model::inspect::TreeNode>> {
        let root = match root {
            None => None,
            Some(TreeRoot::Handle(e)) => {
                self.guard(e.gen)?;
                Some(e.e)
            }
            Some(TreeRoot::Name(name)) => Some(
                self.inner
                    .resolved()
                    .resolve_qualified(&name)
                    .ok_or_else(|| refused(format!("element not found: {name}")))?,
            ),
        };
        let options = sysmlv2_model::inspect::TreeOptions {
            depth,
            references,
            implied,
            ids,
        };
        Ok(sysmlv2_model::inspect::tree(
            self.inner.resolved(),
            root,
            &options,
        ))
    }

    /// `v` with its quantities in the module's units (`set_value_units`).
    fn in_value_units(&mut self, v: EvalValue) -> EvalValue {
        match value_units_mode() {
            sysmlv2_model::eval::UnitDisplay::AsWritten => {
                self.inner.resolved().quantities_as_written(&v)
            }
            sysmlv2_model::eval::UnitDisplay::Si => v,
        }
    }

    fn value_to_py(&self, py: Python<'_>, v: &EvalValue) -> PyResult<Py<PyAny>> {
        match v {
            EvalValue::Boolean(b) => b.into_py_any(py),
            EvalValue::Integer(i) => i.into_py_any(py),
            // Exact numbers stay exact: integers beyond the machine
            // range as `int`, other rationals as `fractions.Fraction`.
            EvalValue::Rational(r) => {
                let (n, d) = r.to_string_parts();
                let int = py.import("builtins")?.getattr("int")?;
                let n = int.call1((n,))?;
                if r.is_integer() {
                    return Ok(n.unbind());
                }
                let d = int.call1((d,))?;
                let fraction = py.import("fractions")?.getattr("Fraction")?;
                Ok(fraction.call1((n, d))?.unbind())
            }
            EvalValue::Real(f) => f.into_py_any(py),
            EvalValue::String(s) => s.into_py_any(py),
            EvalValue::Element(e) | EvalValue::Unbound(e, _) | EvalValue::UnboundMember(e, _) => {
                Ok(Py::new(py, self.mint(*e))?.into_any())
            }
            // An indeterminate result (an operation over an unbound
            // feature) has no element to hand back — Python sees None.
            EvalValue::Indeterminate => Ok(py.None()),
            EvalValue::Quantity(n, unit) => {
                let num = self.value_to_py(py, n)?;
                let unit = unit.display().into_py_any(py)?;
                Ok(PyTuple::new(py, [num, unit])?.unbind().into_any())
            }
            EvalValue::Instance {
                ty_name, fields, ..
            } => {
                let dict = pyo3::types::PyDict::new(py);
                dict.set_item("@type", ty_name)?;
                for (name, value) in fields {
                    dict.set_item(name, self.value_to_py(py, value)?)?;
                }
                Ok(dict.unbind().into_any())
            }
            EvalValue::Sequence(items) => {
                let list = PyList::empty(py);
                for item in items {
                    list.append(self.value_to_py(py, item)?)?;
                }
                Ok(list.unbind().into_any())
            }
        }
    }
}

/// A graph format by its Python name: `"legacy"` (scheme 2, the default)
/// or `"canonical"` (the opt-in scheme 3 of IDS.md).
fn parse_graph_format(name: &str) -> PyResult<sysmlv2_transform::GraphFormat> {
    match name {
        "legacy" => Ok(sysmlv2_transform::GraphFormat::LegacyV2),
        "canonical" => Ok(sysmlv2_transform::GraphFormat::CanonicalV3),
        other => Err(refused(format!(
            "unknown graph format {other:?}: legacy or canonical"
        ))),
    }
}

fn graph_format_name(format: sysmlv2_transform::GraphFormat) -> &'static str {
    match format {
        sysmlv2_transform::GraphFormat::LegacyV2 => "legacy",
        sysmlv2_transform::GraphFormat::CanonicalV3 => "canonical",
        _ => "unknown",
    }
}

#[pymethods]
impl Session {
    /// Open a session over `.sysml` / `.kerml` files. `graph_format` is
    /// `"legacy"` (the default) or `"canonical"`: the opt-in contract in
    /// which a conditional operand is a reference to an owned expression
    /// and a constructor's arguments belong to its result feature (see
    /// IDS.md); the session keeps it through `load_library` and edits, and
    /// a library directory is prepared and cached per format.
    #[staticmethod]
    #[pyo3(signature = (paths, graph_format = "legacy"))]
    fn from_files(paths: Vec<String>, graph_format: &str) -> PyResult<Session> {
        let format = parse_graph_format(graph_format)?;
        let paths: Vec<std::path::PathBuf> =
            paths.into_iter().map(std::path::PathBuf::from).collect();
        let inner = match format {
            sysmlv2_transform::GraphFormat::LegacyV2 => TSession::open(&paths),
            format => TSession::open_with_graph_format(&paths, None, format),
        }
        .map_err(failed)?;
        Ok(Session { inner, gen: 0 })
    }

    /// Open a session over in-memory `(unit name, text)` sources;
    /// `graph_format` as in `from_files`.
    #[staticmethod]
    #[pyo3(signature = (sources, graph_format = "legacy"))]
    fn from_sources(sources: Vec<(String, String)>, graph_format: &str) -> PyResult<Session> {
        let format = parse_graph_format(graph_format)?;
        let inner = match format {
            sysmlv2_transform::GraphFormat::LegacyV2 => TSession::from_sources(sources),
            format => TSession::from_sources_with_graph_format(sources, None, format),
        }
        .map_err(failed)?;
        Ok(Session { inner, gen: 0 })
    }

    /// The graph format this session was opened under: `"legacy"` or
    /// `"canonical"`.
    fn graph_format(&self) -> &'static str {
        graph_format_name(self.inner.graph_format())
    }

    /// Open a session over an interchange JSON document (compact or full
    /// form; Flexo `{payload, identity}` wrapping accepted). Pass `lib`
    /// (a standard-library directory) to name library element ids
    /// during the lift and keep the library loaded for resolution — a
    /// library-typed payload generally needs it. `flexo=True` reads the
    /// payload the way Flexo MMS returns it, deriving the
    /// `owningRelationship` and `owningRelatedElement` it omits from the
    /// owners' `ownedRelationship` and `ownedRelatedElement`; without it
    /// such a payload is refused. `unit_names` names the lifted units:
    /// the i-th name for the i-th document, one name for every document
    /// (see `explicit_ids`); an empty or repeated name, or a list with
    /// more or fewer names than documents, is refused. A name also says
    /// which notation its document is written in, as for a unit of text:
    /// a name ending `.kerml` (in any case) KerML, any other name SysML.
    /// A document that cannot be written in that notation is refused, so
    /// a KerML document needs a `.kerml` name. The documents are the
    /// payload's root namespaces when every element is owned under one of
    /// them, else the payload is one document; the list's length is
    /// checked once the payload has lifted.
    #[staticmethod]
    #[pyo3(signature = (json, lib = None, flexo = false, unit_names = None))]
    fn from_interchange_json(
        json: &str,
        lib: Option<&str>,
        flexo: bool,
        unit_names: Option<Vec<String>>,
    ) -> PyResult<Session> {
        let mut value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| refused(e.to_string()))?;
        if flexo {
            value = sysmlv2_transform::unwrap_flexo(value).map_err(|e| refused(e.to_string()))?;
        }
        let unit_names = unit_names.unwrap_or_default();
        if let Some(i) = unit_names.iter().position(String::is_empty) {
            return Err(refused(format!("unit name {i} is empty")));
        }
        // The unit name prefixes every derived id: two units under one
        // name would share ids.
        if let Some(i) = (1..unit_names.len()).find(|&i| unit_names[..i].contains(&unit_names[i])) {
            return Err(refused(format!(
                "unit name {i} repeats \"{}\"",
                unit_names[i]
            )));
        }
        let lib = lib.map(|dir| sysmlv2_transform::Library::dir(std::path::Path::new(dir)));
        let inner = TSession::from_interchange_json_named(&value, lib.as_ref(), &unit_names)
            .map_err(failed)?;
        // The session's units are the documents: a list that names only
        // some of them, or more than there are, is refused.
        let documents = inner.units().count();
        if !unit_names.is_empty() && unit_names.len() != documents {
            return Err(refused(format!(
                "unit names must name every document: {} name(s) for {documents} document(s)",
                unit_names.len()
            )));
        }
        Ok(Session { inner, gen: 0 })
    }

    /// The ids the loaded document carried where they differ from the ids
    /// this toolkit derives, as sorted `(derived_id, given_id)` pairs
    /// (empty for a session over text): the derived id is the one a
    /// session over the same unit texts and names gives the element, the
    /// given id the one this session exports.
    fn explicit_ids(&self) -> Vec<(String, String)> {
        self.inner
            .explicit_ids()
            .into_iter()
            .map(|(derived, given)| (derived.to_string(), given.to_string()))
            .collect()
    }

    /// Open a session over a compact-form CBOR payload (`bytes`) — the
    /// binary counterpart of `from_interchange_json`; `lib` as there.
    #[staticmethod]
    #[pyo3(signature = (data, lib = None))]
    fn from_compact_cbor(data: &[u8], lib: Option<&str>) -> PyResult<Session> {
        Ok(Session {
            inner: TSession::from_compact_cbor_with_library(data, lib.map(std::path::Path::new))
                .map_err(failed)?,
            gen: 0,
        })
    }

    /// Resolve against a standard-library directory (the sealed-snapshot
    /// cache applies automatically). Invalidates outstanding handles.
    fn load_library(&mut self, dir: &str) -> PyResult<()> {
        self.inner
            .load_library(std::path::Path::new(dir))
            .map_err(failed)?;
        self.gen += 1;
        Ok(())
    }

    /// Resolve a `::`-qualified name to an element handle.
    fn resolve(&mut self, qualified_name: &str) -> Option<Element> {
        let gen = self.gen;
        self.inner
            .resolved()
            .resolve_qualified(qualified_name)
            .map(|e| Element { e, gen })
    }

    /// Evaluate an ad-hoc KerML query expression at the root namespace
    /// (closed-world `istype`, `ownedMember(x)` / `ownedFeature(x)`
    /// reflection — the `sysmlv2 query` semantics).
    fn query(&mut self, py: Python<'_>, expr: &str) -> PyResult<Py<PyAny>> {
        let parsed = parse_expression(expr);
        let Some(ast) = parsed.expr else {
            let msg = parsed
                .diagnostics
                .first()
                .map(|d| d.message.clone())
                .unwrap_or_else(|| "not an expression".into());
            return Err(refused(msg));
        };
        let root = self.inner.resolved().root_scope();
        let value = self.inner.resolved().query(root, &ast).map_err(failed)?;
        let value = self.in_value_units(value);
        self.value_to_py(py, &value)
    }

    /// Evaluate `e`'s bound feature value.
    fn evaluate(&mut self, py: Python<'_>, e: &Element) -> PyResult<Py<PyAny>> {
        self.guard(e.gen)?;
        let value = self.inner.resolved().evaluate(e.e).map_err(failed)?;
        let value = self.in_value_units(value);
        self.value_to_py(py, &value)
    }

    // ---- derived properties (the spec-name read API) ----

    /// The derived property `name` of `e`, by its specification name
    /// (`"ownedFeature"`, `"owningNamespace"`, `"name"`, …): `None` for a
    /// null single value, a `bool` or `str`, an `Element`, a `list` of
    /// elements or of strings; a target outside the model comes back as
    /// an `OutsideReference` (its id, or the spelling that never
    /// resolved). Raises `KeyError` when the element's metaclass does
    /// not declare the property as derived (an owned property is read
    /// with the property accessors) and `NotImplementedError` when the
    /// toolkit does not compute it yet; `derives` tells in advance.
    fn derived(&mut self, py: Python<'_>, e: &Element, name: &str) -> PyResult<Py<PyAny>> {
        use sysmlv2_model::json::{Derived, DerivedValue, Reference};
        self.guard(e.gen)?;
        let reference = |this: &Self, py: Python<'_>, r: Reference| -> PyResult<Py<PyAny>> {
            match r {
                Reference::Element(x) => Ok(Py::new(py, this.mint(x))?.into_any()),
                Reference::External(id) => Ok(Py::new(
                    py,
                    OutsideReference {
                        id: Some(id.to_string()),
                        spelling: None,
                    },
                )?
                .into_any()),
                Reference::Unresolved(spelling) => Ok(Py::new(
                    py,
                    OutsideReference {
                        id: None,
                        spelling: Some(spelling),
                    },
                )?
                .into_any()),
                _ => Err(pyo3::exceptions::PyRuntimeError::new_err(
                    "unsupported reference shape from a newer toolkit",
                )),
            }
        };
        match self.inner.resolved().derived(e.e, name) {
            Derived::NotDeclared => Err(pyo3::exceptions::PyKeyError::new_err(format!(
                "{name} is not a derived property of {}",
                self.inner.resolved().element_type(e.e)
            ))),
            Derived::NotComputed => Err(pyo3::exceptions::PyNotImplementedError::new_err(format!(
                "{name} is not computed by this toolkit yet"
            ))),
            Derived::Value(v) => match v {
                DerivedValue::Null => Ok(py.None()),
                DerivedValue::Bool(b) => b.into_py_any(py),
                DerivedValue::Str(s) => s.into_py_any(py),
                DerivedValue::Strings(ss) | DerivedValue::Literals(ss) => ss.into_py_any(py),
                DerivedValue::Literal(s) => s.into_py_any(py),
                DerivedValue::Element(x) => Ok(Py::new(py, self.mint(x))?.into_any()),
                DerivedValue::Elements(xs) => {
                    let items: Vec<Element> = xs.into_iter().map(|x| self.mint(x)).collect();
                    items.into_py_any(py)
                }
                DerivedValue::Reference(r) => reference(self, py, r),
                DerivedValue::References(rs) => {
                    let mut items: Vec<Py<PyAny>> = Vec::with_capacity(rs.len());
                    for r in rs {
                        items.push(reference(self, py, r)?);
                    }
                    items.into_py_any(py)
                }
                _ => Err(pyo3::exceptions::PyRuntimeError::new_err(
                    "unsupported derived value shape from a newer toolkit",
                )),
            },
        }
    }

    /// What `derived` answers for `name` on elements of `metaclass`,
    /// decided without a model: `"not-declared"`, `"not-computed"`,
    /// `"passthrough"` (the owned side of an inheritance-aware property
    /// until the closure policy is on) or `"exact"`.
    #[staticmethod]
    fn derives(metaclass: &str, name: &str) -> &'static str {
        fidelity_name(sysmlv2_model::json::derives(metaclass, name))
    }

    /// Whether the abstract syntax owns `name` on `metaclass` (an owned
    /// property is read with the property accessors, never with
    /// `derived`).
    #[staticmethod]
    fn is_owned_property(metaclass: &str, name: &str) -> bool {
        sysmlv2_model::json::is_owned_property(metaclass, name)
    }

    /// Every derived property name `derived` can answer on some
    /// metaclass.
    #[staticmethod]
    fn computed_names() -> Vec<&'static str> {
        sysmlv2_model::json::computed_names().collect()
    }

    /// The closure policy `derived` answers under: `"passthrough"` (the
    /// default — the owned side of the inheritance-aware properties),
    /// `"closure"` (their specification definition over the inherited and
    /// imported memberships) or `"closure-implied"` (the same, with the
    /// implied library heritage).
    fn closure_policy(&mut self) -> &'static str {
        closure_policy_name(self.inner.resolved().closure_policy())
    }

    /// Set the closure policy (see `closure_policy`).
    fn set_closure_policy(&mut self, policy: &str) -> PyResult<()> {
        let policy = parse_closure_policy(policy)?;
        self.inner.resolved().set_closure_policy(policy);
        Ok(())
    }

    // ---- navigation ----

    /// The element's qualified name (None for anonymous elements): the
    /// specification's derivation, in which a reserved word used as a
    /// name stays bare (`part::view`). A model property, not source
    /// text — splice `reference_spelling` into generated text instead.
    fn qualified_name(&mut self, e: &Element) -> PyResult<Option<String>> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().element_qualified_name(e.e))
    }

    /// The element's qualified name spelled as reference text that
    /// re-parses in either dialect: reserved words and non-basic names
    /// quoted (`'part'::'view'` where `qualified_name` is `part::view`).
    /// None for anonymous elements.
    fn reference_spelling(&mut self, e: &Element) -> PyResult<Option<String>> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().element_reference_spelling(e.e))
    }

    /// The element's declared name; the specification's `name` (an
    /// unnamed feature named by what it redefines) is `derived(e, "name")`.
    fn name(&mut self, e: &Element) -> PyResult<Option<String>> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().element_name(e.e).map(str::to_string))
    }

    /// The element's abstract-syntax metaclass (`PartUsage`, …).
    fn metaclass(&mut self, e: &Element) -> PyResult<&'static str> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().element_type(e.e))
    }

    /// The element's interchange `@id`.
    fn element_id(&mut self, e: &Element) -> PyResult<String> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().element_id(e.e).to_string())
    }

    /// The owning element (None for document roots).
    fn owner(&mut self, e: &Element) -> PyResult<Option<Element>> {
        self.guard(e.gen)?;
        let gen = self.gen;
        Ok(self.inner.resolved().owner(e.e).map(|e| Element { e, gen }))
    }

    /// Owned members, in declaration order (KerML `ownedMember`).
    fn members(&mut self, e: &Element) -> PyResult<Vec<Element>> {
        self.guard(e.gen)?;
        let gen = self.gen;
        Ok(self
            .inner
            .resolved()
            .owned_members(e.e)
            .into_iter()
            .map(|e| Element { e, gen })
            .collect())
    }

    /// Members owned via FeatureMembership kinds (KerML `ownedFeature`).
    fn features(&mut self, e: &Element) -> PyResult<Vec<Element>> {
        self.guard(e.gen)?;
        let gen = self.gen;
        Ok(self
            .inner
            .resolved()
            .owned_features(e.e)
            .into_iter()
            .map(|e| Element { e, gen })
            .collect())
    }

    /// Explicit FeatureTyping targets (`: T`), resolved.
    fn typings(&mut self, e: &Element) -> PyResult<Vec<Element>> {
        self.guard(e.gen)?;
        let gen = self.gen;
        Ok(self
            .inner
            .resolved()
            .typings(e.e)
            .into_iter()
            .map(|e| Element { e, gen })
            .collect())
    }

    /// Does `e` reach `ancestor` through the explicit specialization
    /// closure?
    fn conforms(&mut self, e: &Element, ancestor: &Element) -> PyResult<bool> {
        self.guard(e.gen)?;
        self.guard(ancestor.gen)?;
        Ok(self.inner.resolved().conforms(e.e, ancestor.e))
    }

    /// Reachability including supported implied library and variation bases.
    /// A negative result does not establish complete non-conformance.
    fn conforms_with_implied(&mut self, e: &Element, ancestor: &Element) -> PyResult<bool> {
        self.guard(e.gen)?;
        self.guard(ancestor.gen)?;
        Ok(self.inner.resolved().conforms_with_implied(e.e, ancestor.e))
    }

    /// Every element of the given metaclass.
    fn elements_of_metaclass(&mut self, ty: &str) -> Vec<Element> {
        let gen = self.gen;
        self.inner
            .resolved()
            .elements_of_metaclass(ty)
            .into_iter()
            .map(|e| Element { e, gen })
            .collect()
    }

    /// Whether the element belongs to a loaded library.
    fn is_library_element(&mut self, e: &Element) -> PyResult<bool> {
        self.guard(e.gen)?;
        Ok(self.inner.resolved().is_library_element(e.e))
    }

    /// The reference sites that resolve to `e` (find-usages).
    fn references(&mut self, e: &Element) -> PyResult<Vec<Reference>> {
        self.guard(e.gen)?;
        let gen = self.gen;
        Ok(self
            .inner
            .resolved()
            .references_to(e.e)
            .into_iter()
            .map(|site| Reference { site, gen })
            .collect())
    }

    // ---- sources and emission ----

    /// The user units as `(model unit index, name, text)`.
    fn units(&self) -> Vec<(usize, String, String)> {
        self.inner
            .units()
            .map(|(i, n, s)| (i, n.to_string(), s.to_string()))
            .collect()
    }

    /// Current text of a unit by model unit index (None for library
    /// units).
    fn source(&self, unit: usize) -> Option<String> {
        self.inner.source(unit).map(str::to_string)
    }

    /// How many references failed to resolve.
    fn unresolved_count(&self) -> usize {
        self.inner.resolved_ref().unresolved_count()
    }

    /// Non-fatal problems from lifting interchange JSON.
    fn warnings(&self) -> Vec<String> {
        self.inner.warnings().to_vec()
    }

    /// Compact interchange JSON (KerML 10.4) for the session's model.
    fn to_compact_json(&self) -> String {
        serde_json::to_string_pretty(&self.inner.to_compact_json()).expect("serializable")
    }

    /// Compact-form CBOR (`bytes`) for the session's model — the
    /// deterministic binary re-encoding of `to_compact_json`, decodable
    /// back to the identical element array.
    fn to_compact_cbor<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.inner.to_compact_cbor())
    }

    /// Decode any snapshot-form s2c payload (compact, id-elided, or
    /// full) to its element array as JSON text, exactly as encoded (no
    /// session lift), naming elided targets through the session's
    /// library. Delta payloads are refused.
    fn decode_cbor(&self, data: &[u8]) -> PyResult<String> {
        self.inner
            .decode_cbor(data)
            .map(|v| v.to_string())
            .map_err(failed)
    }

    /// The s2c delta (`bytes`) from a graph store's branch head to the
    /// session's model, both in the store's spelling, so only real
    /// changes ship. `head_json` is the head's compact element array as
    /// the store hands it back (`decode_cbor` of its s2c snapshot). A
    /// strict delta (the default) carries the model's file layout;
    /// `portable` selects id-keyed identities.
    #[pyo3(signature = (head_json, portable = false))]
    fn delta_cbor_from_head<'py>(
        &self,
        py: Python<'py>,
        head_json: &str,
        portable: bool,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let head: serde_json::Value =
            serde_json::from_str(head_json).map_err(|e| refused(e.to_string()))?;
        let bytes = self
            .inner
            .delta_cbor_from_store_head(&head, portable)
            .map_err(failed)?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Full-form CBOR (`bytes`) — the binary re-encoding of
    /// `to_full_json`. Emit view only; transport the compact form.
    #[pyo3(signature = (recover_refs = true))]
    fn to_full_cbor<'py>(&self, py: Python<'py>, recover_refs: bool) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.inner.to_full_cbor(recover_refs))
    }

    /// Full interchange JSON (derived properties + implied
    /// relationships). With `recover_refs=True`, references that
    /// serialize as dangling ids also carry their source spelling, so a
    /// partial model survives emit → reload losslessly (the Flexo
    /// change-record path).
    ///
    /// `closures` selects the values of the inheritance-aware properties:
    /// `"passthrough"` (the default) writes the owned side and `[]` for
    /// the four closure names whatever `isImpliedIncluded` says;
    /// `"closure"` writes the specification's values over the written
    /// heritage, `"closure-implied"` with the implied library heritage too
    /// (the session's own `closure_policy` is the reads' and does not
    /// select the export's). The closure levels raise `RefusedError` for
    /// an element whose inheritance walk exceeds the resolver's depth
    /// budget.
    #[pyo3(signature = (recover_refs = true, closures = "passthrough"))]
    fn to_full_json(&self, recover_refs: bool, closures: &str) -> PyResult<String> {
        use sysmlv2_model::full::{EmissionPolicy, TextLayout, UnresolvedReferencePolicy};
        let closures = parse_closure_policy(closures)?;
        let unresolved = if recover_refs {
            UnresolvedReferencePolicy::Preserve
        } else {
            UnresolvedReferencePolicy::LegacyDanglingId
        };
        // Written row by row, never held as the document value.
        self.inner
            .to_full_json_text_with_policy(
                EmissionPolicy {
                    unresolved,
                    closures,
                },
                TextLayout::Indented,
            )
            .map_err(refused)
    }

    /// Checked owned/derived property as JSON, with references encoded by ID.
    fn property_json(&mut self, e: &Element, name: &str) -> PyResult<String> {
        self.guard(e.gen)?;
        self.inner
            .resolved()
            .property(e.e, name)
            .map(|v| v.to_string())
            .map_err(refused)
    }

    /// Strict full JSON; refuses approximate or unavailable properties.
    #[allow(clippy::wrong_self_convention)] // Lazy semantic caches require mutable access.
    fn to_full_json_strict(&mut self) -> PyResult<String> {
        self.inner
            .to_full_json_strict()
            .map(|v| v.to_string())
            .map_err(refused)
    }

    /// `to_full_json_strict` with the refusals beside the rows instead of
    /// in place of them, as one JSON document `{"elements": [...],
    /// "issues": [{"elementId", "property", "kind", "reason"}, ...]}`:
    /// every admitted element's row with the properties the checked reader
    /// answered, every refused property absent from its row and listed
    /// once. The rows are schema-invalid wherever a required property is
    /// missing: a report of what can be certified, not an interchange
    /// document (`to_full_json` is that). Raises `RefusedError` only for
    /// what stops the export before the property reads.
    #[allow(clippy::wrong_self_convention)] // Lazy semantic caches require mutable access.
    fn to_full_json_checked(&mut self) -> PyResult<String> {
        self.inner
            .to_full_json_checked()
            .map(|export| export.to_json().to_string())
            .map_err(refused)
    }

    /// Map an interchange document's ids to this session's ids by
    /// qualified name: `[(input id, session id)]`.
    fn id_map_from(&mut self, json: &str) -> PyResult<Vec<(String, String)>> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| refused(e.to_string()))?;
        Ok(self
            .inner
            .id_map_from(&value)
            .into_iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect())
    }

    // ---- editing ----

    /// Respell every reference with the shortest spelling that still
    /// resolves to the same element: bare name where unambiguous,
    /// a qualified suffix where needed, the printed form as the
    /// untouched fallback — verified by reparse; declarations and
    /// interchange ids are untouched. Returns `(respelled, reverted)`
    /// counts. When anything was respelled the session rebuilt:
    /// outstanding handles go stale.
    fn minimize_qualifications(&mut self) -> PyResult<(usize, usize)> {
        let report = self.inner.minimize_qualifications().map_err(refused)?;
        if report.respelled > 0 {
            self.gen += 1;
        }
        Ok((report.respelled, report.reverted))
    }

    /// Start an edit batch against the current session state.
    fn edit(&self) -> EditBatch {
        EditBatch {
            ops: Vec::new(),
            gen: self.gen,
        }
    }

    /// Apply an edit batch: splice, reparse, re-resolve, verify semantic
    /// identity — or raise with the session left untouched. A successful
    /// commit invalidates outstanding handles.
    fn commit(&mut self, batch: &mut EditBatch) -> PyResult<CommitReport> {
        self.guard(batch.gen)?;
        let ops = std::mem::take(&mut batch.ops);
        // Consumed: a batch cannot be committed twice.
        batch.gen = u64::MAX;
        // A library unit's text is not part of the session, so an op
        // that would have to splice one is refused by name here, before
        // the splice planner reaches for source it does not hold.
        for op in &ops {
            let read_only = match op {
                Op::Rename(e, _)
                | Op::SetFeatureValue(e, _)
                | Op::InsertMember(e, _)
                | Op::Remove(e)
                | Op::ExtractDefinition(e, _)
                | Op::InlineDefinition(e) => self
                    .inner
                    .resolved()
                    .is_library_element(*e)
                    .then(|| self.inner.resolved().element_qualified_name(*e)),
                // `retarget` rewrites the site, not what the site will
                // denote: a library element is a legitimate new target.
                Op::Retarget(site, _) => (self.inner.source(site.unit).is_none())
                    .then(|| self.inner.resolved().element_qualified_name(site.target)),
                Op::InsertTopLevel(..) => None,
            };
            if let Some(name) = read_only {
                return Err(refused(format!(
                    "library elements are read-only: {}",
                    name.as_deref().unwrap_or("an anonymous element")
                )));
            }
        }
        let mut builder = self.inner.edit();
        for op in &ops {
            match op {
                Op::Rename(e, n) => {
                    builder.rename(*e, n);
                }
                Op::SetFeatureValue(e, x) => {
                    builder.set_feature_value(*e, x);
                }
                Op::InsertMember(o, t) => {
                    builder.insert_member(*o, t);
                }
                Op::InsertTopLevel(u, t) => {
                    builder.insert_top_level(u, t);
                }
                Op::Remove(e) => {
                    builder.remove(*e);
                }
                Op::Retarget(site, to) => {
                    builder.retarget(site.clone(), *to);
                }
                Op::ExtractDefinition(e, name) => {
                    builder.extract_definition(*e, name.as_deref());
                }
                Op::InlineDefinition(e) => {
                    builder.inline_definition(*e);
                }
            }
        }
        // Every way a commit can fail is a refusal: the batch was
        // rejected at plan time or rolled back at verification.
        let report = builder.commit().map_err(refused)?;
        self.gen += 1;
        Ok(CommitReport {
            id_map: report
                .id_map
                .into_iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            findings: report.findings,
        })
    }

    /// Emit a PlantUML diagram of the session's model. `view`
    /// picks the diagram: `"tree"` (structure: packages, definitions,
    /// usages with attribute compartments, plus composition / typing /
    /// specialization edges), `"interconnection"` (parts as nested
    /// blocks with ports; connections, interfaces, bindings, and flows
    /// as edges), `"state"` (state machines: transitions labelled
    /// `trigger [guard] / effect`, entry/do/exit), `"action"`
    /// (action flows: control nodes, successions, dashed flow edges),
    /// `"sequence"` (lifelines and messages between events, ordered by
    /// event successions), `"case"` (use cases: actors, subjects,
    /// objectives, «include» edges), or `"mixed"` (everything on one
    /// canvas). `element` roots the diagram at one ::-qualified
    /// element; `horizontal` lays it out left-to-right;
    /// `show_values=False` omits `= value` on attribute lines (tree
    /// view). Comment/doc bodies attach as notes (`show_notes=False`
    /// omits); `show_metadata=False` hides metadata;
    /// `show_inherited=True` adds `^`-marked inherited compartment
    /// lines; `show_lib=True` gives referenced library types marked
    /// nodes; `show_imported=True` draws «import» edges;
    /// `line_style="polyline"|"ortho"` picks edge routing;
    /// `std_color=True` colors nodes by metaclass family;
    /// `link_template` embeds `[[hyperlinks]]` (placeholders `{file}`,
    /// `{line}`, `{col}`, `{qname}`, `{id}`) carried into rendered
    /// SVG; `value_units="si"|"asWritten"` picks the units `= value`
    /// quantities show in (by default the module's `set_value_units`
    /// choice). Feed the text to any PlantUML build.
    #[pyo3(signature = (element = None, view = "tree", horizontal = false, show_values = true,
                        show_notes = true, show_metadata = true, show_inherited = false,
                        show_lib = false, show_imported = false, line_style = None,
                        std_color = false, link_template = None, value_units = None))]
    // `&mut self`: rendering resolves lazily through the session's
    // model; the name is the Python API, not a Rust conversion.
    #[allow(clippy::too_many_arguments, clippy::wrong_self_convention)]
    fn to_plantuml(
        &mut self,
        element: Option<&str>,
        view: &str,
        horizontal: bool,
        show_values: bool,
        show_notes: bool,
        show_metadata: bool,
        show_inherited: bool,
        show_lib: bool,
        show_imported: bool,
        line_style: Option<&str>,
        std_color: bool,
        link_template: Option<String>,
        value_units: Option<&str>,
    ) -> PyResult<String> {
        let value_units = match value_units {
            None => value_units_mode(),
            Some(spec) => sysmlv2_model::eval::UnitDisplay::parse(spec).map_err(refused)?,
        };
        let view = match view {
            "tree" => sysmlv2_viz::View::Tree,
            "interconnection" | "ic" => sysmlv2_viz::View::Interconnection,
            "state" => sysmlv2_viz::View::State,
            "action" => sysmlv2_viz::View::Action,
            "sequence" | "seq" => sysmlv2_viz::View::Sequence,
            "case" => sysmlv2_viz::View::Case,
            "mixed" => sysmlv2_viz::View::Mixed,
            other => {
                return Err(refused(format!(
                    "unknown view: {other} (expected tree, interconnection, state, action, sequence, case, or mixed)"
                )));
            }
        };
        let line_style = match line_style {
            None => sysmlv2_viz::LineStyle::Default,
            Some("polyline") => sysmlv2_viz::LineStyle::Polyline,
            Some("ortho") => sysmlv2_viz::LineStyle::Ortho,
            Some(other) => {
                return Err(refused(format!(
                    "unknown line style: {other} (expected polyline or ortho)"
                )));
            }
        };
        let root = match element {
            Some(name) => Some(
                self.inner
                    .resolved()
                    .resolve_qualified(name)
                    .ok_or_else(|| refused(format!("element not found: {name}")))?,
            ),
            None => None,
        };
        let opts = sysmlv2_viz::VizOptions::default()
            .with_direction(if horizontal {
                sysmlv2_viz::Direction::LeftToRight
            } else {
                sysmlv2_viz::Direction::TopToBottom
            })
            .with_show_values(show_values)
            .with_value_units(value_units)
            .with_view(view)
            .with_show_notes(show_notes)
            .with_show_metadata(show_metadata)
            .with_show_inherited(show_inherited)
            .with_show_lib(show_lib)
            .with_show_imported(show_imported)
            .with_line_style(line_style)
            .with_std_color(std_color)
            .with_link_template(link_template);
        Ok(sysmlv2_viz::plantuml(self.inner.resolved(), root, &opts))
    }

    /// The ownership tree under `root` as JSON text — the document
    /// `sysmlv2 tree --format json` writes: a list of nodes
    /// `{metaclass, name?, qualifiedName?, id?, library?, site?,
    /// references?, relationships: [{metaclass, id?, implied?,
    /// references?, children}], truncated?}`. Ownership makes the
    /// hierarchy — an element lists the relationships it owns, a
    /// relationship the elements it owns in turn — and every other end
    /// of a relationship (a typing's `type`, a subclassification's
    /// `superclassifier`, an import's namespace, an alias's `memberElement`) is
    /// a reference `{property, target: {metaclass, name?,
    /// qualifiedName?, library?, outside?, id?, spelling?}}`, never
    /// expanded, so a library is entered only through a chosen root.
    /// `root` is an element handle or a qualified name; `None` starts
    /// at every top-level element. `depth` bounds the ownership levels
    /// (a node past it is `truncated`); `references=False` keeps the
    /// ownership alone; `implied=True` adds the implied relationships
    /// (the library specializations of each kind, the positional
    /// redefinitions) and the elements they generate; `ids=True`
    /// carries the interchange ids. Raises `sysmlv2.RefusedError` for a
    /// name that does not resolve or a stale handle.
    #[pyo3(signature = (root = None, depth = None, references = true, implied = false, ids = false))]
    fn tree_json(
        &mut self,
        root: Option<TreeRoot>,
        depth: Option<usize>,
        references: bool,
        implied: bool,
        ids: bool,
    ) -> PyResult<String> {
        let nodes = self.tree_nodes(root, depth, references, implied, ids)?;
        Ok(serde_json::to_string(&nodes).expect("serializable"))
    }

    /// The ownership tree under `root` as the box-drawing text
    /// `sysmlv2 tree` prints: the root by its qualified name, each owned
    /// element by its name, `property → qualified name [Metaclass]
    /// [library]` per reference, `(unresolved)` on a spelling that did
    /// not resolve, `(implied)` on an implied relationship and `…` where
    /// `depth` cut the walk. The arguments are `tree_json`'s.
    #[pyo3(signature = (root = None, depth = None, references = true, implied = false, ids = false))]
    fn tree_text(
        &mut self,
        root: Option<TreeRoot>,
        depth: Option<usize>,
        references: bool,
        implied: bool,
        ids: bool,
    ) -> PyResult<String> {
        let nodes = self.tree_nodes(root, depth, references, implied, ids)?;
        Ok(sysmlv2_model::inspect::render(&nodes))
    }

    fn __repr__(&self) -> String {
        let names: Vec<String> = self.inner.units().map(|(_, n, _)| n.to_string()).collect();
        format!("<Session [{}] gen {}>", names.join(", "), self.gen)
    }
}

/// One `check` finding: the `sysmlv2 check` verdict shape with a 1-based
/// line/column position in its unit's source.
#[pyclass(frozen)]
struct Finding {
    /// `"error"` or `"warning"`.
    #[pyo3(get)]
    severity: String,
    /// `"parse"`, `"context"`, `"referential"` or `"semantic"`: the
    /// pipeline stage that produced the finding. Only `"parse"` findings
    /// keep a unit out of a session.
    #[pyo3(get)]
    stage: String,
    #[pyo3(get)]
    message: String,
    /// Unit name of the source the finding is in (as passed to `check`).
    #[pyo3(get)]
    unit: String,
    #[pyo3(get)]
    line: u32,
    #[pyo3(get)]
    col: u32,
    /// The normative rule a semantic finding reports, such as
    /// `"validateSatisfyRequirementUsageReference"`; `None` when the
    /// finding names none.
    #[pyo3(get)]
    rule: Option<String>,
}

#[pymethods]
impl Finding {
    fn __repr__(&self) -> String {
        format!(
            "<Finding {}: {} at {}:{}:{}>",
            self.severity, self.message, self.unit, self.line, self.col
        )
    }
}

/// Check in-memory `(unit name, text)` sources the way `sysmlv2 check`
/// does: per-unit parse and body-context validation always; referential
/// and semantic checks against the standard library when `lib` is given
/// (loaded through the sealed-snapshot cache). Unit names ending in
/// `.kerml` parse as KerML.
///
/// Model problems come back as [`Finding`]s — a broken parse is a
/// finding, not an exception. Exceptions are reserved for operational
/// failures (unreadable library directory).
///
/// The inputs are owned, so the check itself runs with the interpreter
/// released: a library-backed check takes seconds, and other threads
/// keep running for the whole of it.
// Owned: borrowed arguments cannot cross into a released interpreter.
#[allow(clippy::needless_pass_by_value)]
#[pyfunction]
#[pyo3(signature = (sources, lib = None))]
fn check(
    py: Python<'_>,
    sources: Vec<(String, String)>,
    lib: Option<std::path::PathBuf>,
) -> PyResult<Vec<Finding>> {
    let findings = py
        .detach(|| sysmlv2_transform::check_sources(&sources, lib.as_deref()))
        .map_err(failed)?;
    Ok(findings
        .into_iter()
        .map(|f| Finding {
            severity: match f.severity {
                sysmlv2_transform::Severity::Error => "error".to_string(),
                sysmlv2_transform::Severity::Warning => "warning".to_string(),
            },
            stage: f.stage.as_str().to_string(),
            message: f.message,
            unit: f.unit,
            line: f.line,
            col: f.col,
            rule: f.code.map(str::to_string),
        })
        .collect())
}

/// Push-driven Language Server (`sysmlv2-lsp`): feed one client→server
/// LSP JSON-RPC message (as produced by any LSP client library — e.g.
/// `pygls`, or a hand-rolled `{"jsonrpc": "2.0", ...}` dict dumped to
/// text), get back the server→client messages it produced, each a
/// JSON-RPC string to parse and dispatch. This is the exact same
/// engine `sysmlv2 lsp` serves over stdio and the WASM binding drives
/// from the browser, so completion, semantic tokens (highlighting),
/// document symbols (outline), hover, definition, references, rename,
/// code actions, and diagnostics all come for free — there is nothing
/// here `Session` needs to duplicate.
///
/// Typical use from a Jupyter kernel/server extension: construct one
/// `LspServer` per process (or one per notebook), send `initialize` +
/// `initialized`, then `textDocument/didOpen` a cell's buffer and pull
/// `textDocument/completion` / `textDocument/semanticTokens/full` /
/// `textDocument/documentSymbol` as needed — no subprocess, no stdio
/// pipe, no JSON-RPC framing (`Content-Length` headers): each message
/// is a plain string in, plain strings out.
#[pyclass(unsendable)]
struct LspServer {
    inner: sysmlv2_lsp::PushServer,
}

#[pymethods]
impl LspServer {
    /// The syntax-tier-only server (no standard library): diagnostics,
    /// formatting, outline, and semantic tokens work fully; completion
    /// and navigation see only the open documents' own declarations.
    #[new]
    fn new() -> LspServer {
        LspServer {
            inner: sysmlv2_lsp::PushServer::new(),
        }
    }

    /// A server whose navigation and completions also see a standard
    /// library: `[(unit name, text)]` sources, optionally with a
    /// sealed resolution snapshot (`LibraryCache::to_bytes`) recorded
    /// against the same units — makes library resolution replay
    /// instead of search.
    #[staticmethod]
    #[pyo3(signature = (lib_sources, snapshot = None))]
    fn with_library(lib_sources: Vec<(String, String)>, snapshot: Option<Vec<u8>>) -> LspServer {
        LspServer {
            inner: sysmlv2_lsp::PushServer::with_library_sources(lib_sources, snapshot),
        }
    }

    /// Seed (or replace) the navigation workspace: every model unit the
    /// host knows about, as `[(uri string, text)]` — the same uri
    /// strings documents are opened under. Open-document texts overlay
    /// these, so definition/references/hover/completion cross into
    /// units that are not open. Returns server→client messages the
    /// re-seed produced (refresh requests for clients that support
    /// them) — relay them exactly like `handle`'s output.
    fn set_workspace(&mut self, units: Vec<(String, String)>) -> PyResult<Vec<String>> {
        self.inner.set_workspace_sources(units);
        self.inner.take_outbound().map_err(failed)
    }

    /// Handle one JSON-RPC message string (a request or a
    /// notification); returns the server→client messages it produced,
    /// in order, each a JSON-RPC string. The first message of a
    /// session must be an `initialize` request.
    fn handle(&mut self, msg: &str) -> PyResult<Vec<String>> {
        self.inner.handle(msg).map_err(failed)
    }

    /// Drop cached navigation sessions after a host-side engine
    /// reconfiguration (e.g. `set_unit_spelling_expansion`) that
    /// changes answers without any source changing. Returns the
    /// refresh requests to relay, like `set_workspace`.
    fn invalidate_sessions(&mut self) -> PyResult<Vec<String>> {
        self.inner.invalidate_sessions();
        self.inner.take_outbound().map_err(failed)
    }

    /// Set whether evaluated-value inlay hints that restate the
    /// declared expression verbatim are suppressed (default on).
    /// Returns the refresh requests to relay, like `set_workspace`.
    fn set_hide_redundant_value_hints(&mut self, on: bool) -> PyResult<Vec<String>> {
        self.inner.set_hide_redundant_value_hints(on);
        self.inner.take_outbound().map_err(failed)
    }

    /// Set how evaluated-value inlay hints, hover values and range hints
    /// write a rational without a terminating decimal expansion, as a
    /// spec string: `exact` (the default), `approx`, `overline`,
    /// `parens` or `unicode`, then optional `key=value` settings
    /// (`digits`, `period`, `mixed`, `slash`, `glyphs`,
    /// `fraction-digits`). Raises `ValueError` on a spec it cannot read.
    /// Returns the refresh requests to relay, like `set_workspace`.
    fn set_number_format(&mut self, spec: &str) -> PyResult<Vec<String>> {
        let format =
            sysmlv2_model::numfmt::NumberFormat::parse(spec).map_err(PyValueError::new_err)?;
        self.inner.set_number_format(format);
        self.inner.take_outbound().map_err(failed)
    }

    /// Set which units evaluated-value inlay hints, range hints,
    /// violated-verdict code lenses and hover values show quantities in:
    /// `si` (the default) or `asWritten`. Raises `ValueError` on any
    /// other mode. Returns the refresh requests to relay, like
    /// `set_workspace`.
    fn set_value_hint_units(&mut self, mode: &str) -> PyResult<Vec<String>> {
        let units = sysmlv2_model::eval::UnitDisplay::parse(mode).map_err(PyValueError::new_err)?;
        self.inner.set_value_hint_units(units);
        self.inner.take_outbound().map_err(failed)
    }

    /// Set whether accepting a unit completion inside an untyped
    /// attribute's quantity bracket also declares the type the unit
    /// determines (default on). Takes effect on the next completion
    /// request.
    fn set_infer_unit_types(&mut self, on: bool) {
        self.inner.set_infer_unit_types(on);
    }
}

/// Whether the module shows quantities in the units they were written in
/// (`set_value_units`); process-wide.
static VALUE_UNITS_AS_WRITTEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn value_units_mode() -> sysmlv2_model::eval::UnitDisplay {
    if VALUE_UNITS_AS_WRITTEN.load(std::sync::atomic::Ordering::Relaxed) {
        sysmlv2_model::eval::UnitDisplay::AsWritten
    } else {
        sysmlv2_model::eval::UnitDisplay::Si
    }
}

/// Choose the units evaluated quantities come back in across the module:
/// `"si"`, the default, keeps the evaluator's units (a bracket's unit,
/// kept through sums and scaling, and SI units for a product, quotient or
/// power: `10 ['in'] / (2 [s])` is `(0.127, "m/s")`); `"asWritten"` uses
/// the units each value was written in, where they cover its dimensions
/// (`(5, "in/s")`). It applies to what `Session.query` and
/// `Session.evaluate` return and is the default of `to_plantuml`'s
/// `value_units`. Evaluation is unchanged. Process-wide; a language
/// server keeps its own `set_value_hint_units`. Raises `ValueError` on
/// any other mode.
#[pyfunction]
fn set_value_units(mode: &str) -> PyResult<()> {
    let as_written =
        match sysmlv2_model::eval::UnitDisplay::parse(mode).map_err(PyValueError::new_err)? {
            sysmlv2_model::eval::UnitDisplay::Si => false,
            sysmlv2_model::eval::UnitDisplay::AsWritten => true,
        };
    VALUE_UNITS_AS_WRITTEN.store(as_written, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// The module's `set_value_units` choice: `"si"` or `"asWritten"`.
#[pyfunction]
fn value_units() -> &'static str {
    value_units_mode().as_str()
}

/// The strict s2c delta that turns one graph store's state into
/// another's: what a push or pull between two stores sends. `base` is
/// the receiving branch's head and `target` the sending side's state,
/// each an s2c snapshot as a store serves it. The target's ids are
/// rebased onto the base by ownership path, its file layout rides along,
/// and the delta is applied to the base before it is returned. Returns
/// `(payload, result_digest, fallback)`: the delta `bytes`; the state
/// digest the receiving store reports for its new head (record it as the
/// expected head); and `None` when the rebase was used, else why not (it
/// collided or its delta did not apply, so the delta keeps the target's
/// own ids).
#[pyfunction]
fn store_delta_cbor<'py>(
    py: Python<'py>,
    base: &[u8],
    target: &[u8],
) -> PyResult<(Bound<'py, PyBytes>, String, Option<String>)> {
    let delta = sysmlv2_cbor::store_delta_cbor(base, target).map_err(failed)?;
    Ok((
        PyBytes::new(py, &delta.bytes),
        delta.result_digest.to_string(),
        delta.fallback,
    ))
}

/// Enable or disable expanding quoted power-product unit spellings
/// (`'m³⋅s⁻²'` parsed into `m³/s²` when the unit element carries no
/// definition or conversion of its own). On by default; process-wide.
#[pyfunction]
fn set_unit_spelling_expansion(on: bool) {
    sysmlv2_model::eval::set_unit_spelling_expansion(on);
}

/// SysML v2 / KerML toolkit: sessions over textual models or interchange
/// JSON, KerML-expression queries, and verified span-splice
/// transformations.
///
/// Every call parses on the thread that makes it, which this module
/// neither creates nor resizes. The parser bounds how deeply a source may
/// nest, and that bound assumes a stack large enough to descend that far;
/// a thread that has less overflows on input the parser accepts, and a
/// stack overflow ends the interpreter rather than raising anything
/// catchable. Sources written by hand never come close. For
/// machine-generated ones, raise `threading.stack_size` to 16 MiB before
/// the thread that will parse — the tour in `SDK.md` shows it.
#[pymodule]
fn sysmlv2(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<Session>()?;
    m.add_class::<Element>()?;
    m.add_class::<OutsideReference>()?;
    m.add_class::<Reference>()?;
    m.add_class::<EditBatch>()?;
    m.add_class::<CommitReport>()?;
    m.add_class::<Finding>()?;
    m.add_class::<LspServer>()?;
    m.add("Error", m.py().get_type::<Error>())?;
    m.add("RefusedError", refused_class(m.py())?)?;
    m.add("FailedError", failed_class(m.py())?)?;
    m.add_function(wrap_pyfunction!(check, m)?)?;
    m.add_function(wrap_pyfunction!(set_unit_spelling_expansion, m)?)?;
    m.add_function(wrap_pyfunction!(store_delta_cbor, m)?)?;
    m.add_function(wrap_pyfunction!(set_value_units, m)?)?;
    m.add_function(wrap_pyfunction!(value_units, m)?)?;
    Ok(())
}
