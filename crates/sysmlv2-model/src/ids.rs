//! Graph-derived element ids (IDS.md) — the **value-side
//! twin** of the builder's `assign_user_ids`: recomputes every
//! non-root element id of a compact interchange element array from
//! structure + names alone. The corpus gate holds it equal to the
//! builder's assignment; the CBOR id-elision mode will use it as its
//! verifier and decoder.
//!
//! Derivation: `id(child) = uuid5(id(parent), segment)` — the
//! *parent's payload id* is the namespace, so one divergent parent
//! never cascades into its subtree. Segments per IDS.md (id
//! scheme 2): a single-member membership with a named member chains
//! **past the membership** — the member takes `"::" + escaped
//! id-name` directly under its owner and the membership takes `"m"`
//! under the member; alias memberships take `"::" + escapedName`;
//! everything else is positional `r{i}`/`e{j}`. Named segments claim
//! owner scope first-come; a collision drops the pair back to the
//! positional chain. Id-names resolve through the graph (declared,
//! else the KerML 8.2.3.5 effective-name fixpoint; external targets
//! through `external_name`).

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use sysmlv2_syntax::ast::escape_name;
use uuid::Uuid;

/// Why a derivation could not run over a payload. A caller distinguishes
/// a malformed payload (every variant but the last) from a payload that
/// is well formed but does not carry enough identity to complete an
/// assignment ([`IdError::NoIdentity`], reachable only from
/// [`assign_ids`]).
///
/// Non-exhaustive: the derivation may come to distinguish further
/// malformed shapes, and naming one is not a breaking change.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IdError {
    /// The payload is not a flat array of elements.
    NotAnElementArray,
    /// The element at this index is not a JSON object.
    NotAnObject(usize),
    /// The element at this index carries no string `@id`.
    MissingId(usize),
    /// The element at this index carries no string `@type`.
    MissingType(usize),
    /// An `@id` that is not a UUID, so nothing can chain from it.
    InvalidId(String),
    /// The element at this index has neither a derivable id nor an
    /// exception entry naming it.
    NoIdentity(usize),
}

impl std::fmt::Display for IdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IdError::NotAnElementArray => f.write_str("compact payload is a flat element array"),
            IdError::NotAnObject(i) => write!(f, "element {i} is an object"),
            IdError::MissingId(i) => write!(f, "element {i} has a string @id"),
            IdError::MissingType(i) => write!(f, "element {i} has a string @type"),
            IdError::InvalidId(id) => write!(f, "invalid @id `{id}`"),
            IdError::NoIdentity(i) => {
                write!(f, "element {i}: no derivable id and no exception entry")
            }
        }
    }
}

impl std::error::Error for IdError {}

impl From<IdError> for String {
    fn from(error: IdError) -> String {
        error.to_string()
    }
}

/// Preserve the unresolved spelling convention used by structural identity
/// paths. Recovery annotations must use the same suffix, including quotes;
/// decoding a name here would change existing identities.
pub(crate) fn reference_path_name(spelling: &str) -> &str {
    spelling.rsplit("::").next().unwrap_or(spelling)
}

/// A compact element array as the id derivation reads it: `n` elements
/// at positions `0..n`, each with its metaclass, its id, the positions
/// its two ownership lists name, the names it declares and the
/// references the naming rule follows. [`derive_ids`] reads a
/// [`Value`] array through it; an encoder that holds the elements some
/// other way implements it, and [`derive_ids_of`] runs the derivation
/// over them without the array being made. An implementation seam, not
/// an API: the slot numbering, the property-name keys and the shape each
/// method answers are the derivation's own.
#[doc(hidden)]
pub trait IdGraph {
    /// The number of elements.
    fn len(&self) -> usize;

    /// Whether there are no elements.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Element `i`'s `@id` as a UUID, or [`IdError::InvalidId`].
    fn uuid(&self, i: usize) -> Result<Uuid, IdError>;

    /// Element `i`'s `@type`.
    fn ty(&self, i: usize) -> &str;

    /// The positions element `i`'s `ownedRelationship` (`slot` 0) or
    /// `ownedRelatedElement` (`slot` 1) list names, in list order,
    /// targets outside the payload left out.
    fn owned(&self, i: usize, slot: usize) -> &[usize];

    /// Element `i`'s `declaredName`, else its `declaredShortName`.
    fn declared_name(&self, i: usize) -> Option<&str>;

    /// Element `i`'s `memberName`, else its `memberShortName`.
    fn member_name(&self, i: usize) -> Option<&str>;

    /// The position of the element `i`'s `owningRelationship` names,
    /// when it is in the payload.
    fn owning_relationship(&self, i: usize) -> Option<usize>;

    /// What element `i`'s `redefinedFeature` or `referencedFeature`
    /// (`key`) names: a `@ref` is symbolic, a `@id` names an element in
    /// the payload or outside it, and anything else names nothing.
    fn feature_reference(&self, i: usize, key: &str) -> Option<Target<'_>>;

    /// The element `i`'s `chainingFeature` names by `@id`, in the
    /// payload or outside it; never [`Target::Symbolic`].
    fn chaining_feature(&self, i: usize) -> Option<Target<'_>>;
}

/// What a reference property of an [`IdGraph`] names.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// A `@ref`, as spelled.
    Symbolic(&'a str),
    /// An element of the payload, by position.
    Local(usize),
    /// An element outside the payload, by its `@id` text.
    External(&'a str),
}

/// Per element of `compact` (payload order): the graph-derived id, or
/// `None` where the scheme assigns rather than derives (document
/// roots) or the element is unreachable from any root. `external_name`
/// names reference targets outside the payload (library elements),
/// keyed by the target's id text. Derivation chains from each
/// parent's **payload** id, so one divergent parent never cascades.
pub fn derive_ids(
    compact: &Value,
    external_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Option<Uuid>>, IdError> {
    derive_ids_of(&ValueGraph::new(compact)?, external_name)
}

/// [`derive_ids`] of the elements `graph` holds, however it holds them.
#[doc(hidden)]
pub fn derive_ids_of(
    graph: &impl IdGraph,
    external_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Option<Uuid>>, IdError> {
    Ok(walk(graph, external_name, None, None)?.0)
}

/// Per element of `compact` (payload order): the ownership path that
/// seeds its id derivation — the payload index of its root plus the
/// `/`-joined segment chain (roots carry an empty chain) — or `None`
/// for elements unreachable from any root. Paths are a function of
/// structure + names alone, so two payloads walked with the same
/// `external_name` give structurally corresponding elements equal
/// paths no matter how their ids were produced.
pub fn segment_paths(
    compact: &Value,
    external_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Option<(usize, String)>>, IdError> {
    let mut keys = PathKeys::new();
    Ok(segment_path_keys(compact, external_name, &mut keys)?
        .into_iter()
        .map(|path| path.map(|(root, key)| (root, keys.spell(key))))
        .collect())
}

/// [`segment_paths`], each chain as its key in `keys` instead of its
/// text. Two chains have one key exactly when they have the same
/// segments, whichever payload they were walked in, so payloads walked
/// into the same `keys` pair by key. A chain's text is as long as the
/// element is deeply owned, and a comma list nests one pair per value:
/// pairing by text costs the square of such a list's length.
pub fn segment_path_keys(
    compact: &Value,
    external_name: &dyn Fn(&str) -> Option<String>,
    keys: &mut PathKeys,
) -> Result<Vec<Option<(usize, PathKey)>>, IdError> {
    Ok(walk(&ValueGraph::new(compact)?, external_name, None, Some(keys))?.1)
}

/// A segment chain of [`segment_path_keys`], as [`PathKeys`] names it.
/// Keys of two tables are unrelated.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PathKey(u32);

/// The segment chains of one or more walks, each held once as its last
/// segment and the key of the chain before it.
#[derive(Default)]
pub struct PathKeys {
    /// Each distinct segment once: chains are made of few (`e0`, `r1`, `m`,
    /// the names).
    segments: Vec<Box<str>>,
    segment_index: HashMap<Box<str>, u32>,
    /// Per key: the chain before it and its last segment. The empty chain
    /// is key zero and has neither.
    links: Vec<(PathKey, u32)>,
    index: HashMap<(PathKey, u32), PathKey>,
}

impl PathKeys {
    /// The empty chain: a root's.
    pub const ROOT: PathKey = PathKey(0);

    /// No chains but the empty one.
    #[must_use]
    pub fn new() -> PathKeys {
        PathKeys::default()
    }

    /// The chain `parent` extended by `seg`.
    pub fn child(&mut self, parent: PathKey, seg: &str) -> PathKey {
        let seg = match self.segment_index.get(seg) {
            Some(&known) => known,
            None => {
                let next = u32::try_from(self.segments.len()).expect("fewer than 2^32 segments");
                self.segments.push(seg.into());
                self.segment_index.insert(seg.into(), next);
                next
            }
        };
        self.child_by_segment(parent, seg)
    }

    fn child_by_segment(&mut self, parent: PathKey, seg: u32) -> PathKey {
        if let Some(&found) = self.index.get(&(parent, seg)) {
            return found;
        }
        let key = PathKey(u32::try_from(self.links.len() + 1).expect("fewer than 2^32 chains"));
        self.links.push((parent, seg));
        self.index.insert((parent, seg), key);
        key
    }

    /// The chain `parent` extended by `seg`, if a walk made it.
    #[must_use]
    pub fn find_child(&self, parent: PathKey, seg: &str) -> Option<PathKey> {
        let seg = *self.segment_index.get(seg)?;
        self.index.get(&(parent, seg)).copied()
    }

    fn link(&self, key: PathKey) -> Option<(PathKey, u32)> {
        self.links.get((key.0 as usize).checked_sub(1)?).copied()
    }

    /// The chain before `key`'s last segment; `None` for the empty chain.
    #[must_use]
    pub fn parent(&self, key: PathKey) -> Option<PathKey> {
        Some(self.link(key)?.0)
    }

    /// `key`'s last segment; `None` for the empty chain.
    #[must_use]
    pub fn segment(&self, key: PathKey) -> Option<&str> {
        Some(&self.segments[self.link(key)?.1 as usize])
    }

    /// The chain's text: its segments joined by `/`.
    #[must_use]
    pub fn spell(&self, key: PathKey) -> String {
        let mut segments = Vec::new();
        let mut at = key;
        while let Some((parent, seg)) = self.link(at) {
            segments.push(&*self.segments[seg as usize]);
            at = parent;
        }
        segments.reverse();
        segments.join("/")
    }

    /// `key` with the empty chain it starts from replaced by `prefix`:
    /// the chain of the same segments under `prefix`. `memo` holds the
    /// chains already moved under this `prefix`, so moving every chain
    /// of a walk costs one step per chain.
    pub fn rebase(
        &mut self,
        key: PathKey,
        prefix: PathKey,
        memo: &mut HashMap<PathKey, PathKey>,
    ) -> PathKey {
        let mut pending = Vec::new();
        let mut at = key;
        let mut moved = loop {
            if let Some(&known) = memo.get(&at) {
                break known;
            }
            let Some((parent, seg)) = self.link(at) else {
                break prefix;
            };
            pending.push((at, seg));
            at = parent;
        };
        while let Some((next, seg)) = pending.pop() {
            moved = self.child_by_segment(moved, seg);
            memo.insert(next, moved);
        }
        moved
    }
}

/// Compute the **final** id of every element of a payload whose `@id`
/// strings are placeholders (the CBOR id-elision decode path):
/// element `k`'s id is `exceptions[k]` when present, else
/// `uuid5(final(parent), segment)` — chaining from *computed* finals,
/// since the payload carries no real ids. Roots and unreachable
/// elements must have exceptions; a missing one is an error.
pub fn assign_ids(
    compact: &Value,
    exceptions: &HashMap<usize, Uuid>,
    external_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Uuid>, IdError> {
    let graph = ValueGraph::new(compact)?;
    let derived = walk(&graph, external_name, Some(exceptions), None)?.0;
    derived
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            exceptions
                .get(&i)
                .copied()
                .or(d)
                .ok_or(IdError::NoIdentity(i))
        })
        .collect()
}

type SegmentPaths = Vec<Option<(usize, PathKey)>>;

/// The ownership paths built during a walk, when they are wanted. Only
/// [`segment_path_keys`] reads them: an id derivation, which every
/// encoded payload runs, keeps none.
struct Trail<'a>(Option<(&'a mut PathKeys, SegmentPaths)>);

impl<'a> Trail<'a> {
    fn new(n: usize, keys: Option<&'a mut PathKeys>) -> Trail<'a> {
        Trail(keys.map(|keys| (keys, vec![None; n])))
    }

    /// A root's path: itself, and no segments.
    fn seed(&mut self, root: usize) {
        if let Some((_, paths)) = self.0.as_mut() {
            paths[root] = Some((root, PathKeys::ROOT));
        }
    }

    /// `child`'s path is `parent`'s extended by `seg`. A parent with no
    /// path (unreachable from any root) gives its children none either.
    fn extend(&mut self, child: usize, parent: usize, seg: &str) {
        let Some((keys, paths)) = self.0.as_mut() else {
            return;
        };
        let Some((root, parent_path)) = paths[parent] else {
            return;
        };
        paths[child] = Some((root, keys.child(parent_path, seg)));
    }

    fn finish(self, n: usize) -> SegmentPaths {
        self.0.map_or_else(|| vec![None; n], |(_, paths)| paths)
    }
}

/// A [`Value`] element array as an [`IdGraph`]: the elements borrowed,
/// indexed by `@id` text, with both ownership lists resolved once — the
/// name fixpoint reads the relationship list of every element on every
/// pass, and the walk reads both again.
struct ValueGraph<'a> {
    elems: &'a [Value],
    index: HashMap<&'a str, usize>,
    owned: [Vec<Vec<usize>>; 2],
}

impl<'a> ValueGraph<'a> {
    /// `compact` as a graph, or why it is not an element array.
    fn new(compact: &'a Value) -> Result<Self, IdError> {
        let elems = compact.as_array().ok_or(IdError::NotAnElementArray)?;
        let n = elems.len();
        let mut index: HashMap<&str, usize> = HashMap::with_capacity(n);
        for (i, e) in elems.iter().enumerate() {
            let o = e.as_object().ok_or(IdError::NotAnObject(i))?;
            let id = o
                .get("@id")
                .and_then(Value::as_str)
                .ok_or(IdError::MissingId(i))?;
            o.get("@type")
                .and_then(Value::as_str)
                .ok_or(IdError::MissingType(i))?;
            index.insert(id, i);
        }
        // A reference list property → in-payload target indices, in order.
        let targets = |i: usize, key: &str| -> Vec<usize> {
            match elems[i].get(key) {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| v.get("@id").and_then(Value::as_str))
                    .filter_map(|s| index.get(s).copied())
                    .collect(),
                _ => Vec::new(),
            }
        };
        let owned = [
            (0..n).map(|i| targets(i, "ownedRelationship")).collect(),
            (0..n).map(|i| targets(i, "ownedRelatedElement")).collect(),
        ];
        Ok(Self {
            elems,
            index,
            owned,
        })
    }

    fn obj(&self, i: usize) -> &'a serde_json::Map<String, Value> {
        self.elems[i].as_object().expect("checked at construction")
    }

    fn id_str(&self, i: usize) -> &'a str {
        self.obj(i).get("@id").and_then(Value::as_str).unwrap()
    }

    /// The element an `@id` text names, in the payload or outside it.
    fn named(&self, id: &'a str) -> Target<'a> {
        match self.index.get(id) {
            Some(&t) => Target::Local(t),
            None => Target::External(id),
        }
    }
}

impl IdGraph for ValueGraph<'_> {
    fn len(&self) -> usize {
        self.elems.len()
    }

    fn uuid(&self, i: usize) -> Result<Uuid, IdError> {
        Uuid::parse_str(self.id_str(i)).map_err(|_| IdError::InvalidId(self.id_str(i).to_string()))
    }

    fn ty(&self, i: usize) -> &str {
        self.obj(i)
            .get("@type")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    fn owned(&self, i: usize, slot: usize) -> &[usize] {
        &self.owned[slot][i]
    }

    fn declared_name(&self, i: usize) -> Option<&str> {
        let o = self.obj(i);
        o.get("declaredName")
            .and_then(Value::as_str)
            .or_else(|| o.get("declaredShortName").and_then(Value::as_str))
    }

    fn member_name(&self, i: usize) -> Option<&str> {
        let o = self.obj(i);
        o.get("memberName")
            .and_then(Value::as_str)
            .or_else(|| o.get("memberShortName").and_then(Value::as_str))
    }

    fn owning_relationship(&self, i: usize) -> Option<usize> {
        self.obj(i)
            .get("owningRelationship")
            .and_then(|v| v.get("@id"))
            .and_then(Value::as_str)
            .and_then(|id| self.index.get(id).copied())
    }

    fn feature_reference(&self, i: usize, key: &str) -> Option<Target<'_>> {
        let target = self.obj(i).get(key)?;
        if let Some(s) = target.get("@ref").and_then(Value::as_str) {
            return Some(Target::Symbolic(s));
        }
        Some(self.named(target.get("@id").and_then(Value::as_str)?))
    }

    fn chaining_feature(&self, i: usize) -> Option<Target<'_>> {
        Some(self.named(self.obj(i).get("chainingFeature")?.get("@id")?.as_str()?))
    }
}

fn walk(
    g: &impl IdGraph,
    external_name: &dyn Fn(&str) -> Option<String>,
    finals: Option<&HashMap<usize, Uuid>>,
    keys: Option<&mut PathKeys>,
) -> Result<(Vec<Option<Uuid>>, SegmentPaths), IdError> {
    let n = g.len();
    let ty = |i: usize| g.ty(i);
    let owned_rels = |i: usize| g.owned(i, 0);
    let owned_elems = |i: usize| g.owned(i, 1);

    // Names: declared, else the graph-effective fixpoint. This is the
    // id-segment reading of the one naming rule — see
    // `full::effective_name_of` for the rule and its other
    // implementations; a change to one belongs in all of them.
    let mut names: Vec<Option<String>> = (0..n)
        .map(|i| g.declared_name(i).map(str::to_owned))
        .collect();
    let effective = |i: usize, names: &[Option<String>]| -> Option<String> {
        let membership = g.owning_relationship(i).map(ty);
        let named_reference = crate::json::naming::reference_names_feature(ty(i), membership)
            .then(|| {
                owned_rels(i)
                    .iter()
                    .copied()
                    .find(|&r| ty(r) == "ReferenceSubsetting")
            })
            .flatten();
        for &r in owned_rels(i) {
            if named_reference.is_some() && Some(r) != named_reference {
                continue;
            }
            let key = match ty(r) {
                "Redefinition" => "redefinedFeature",
                "ReferenceSubsetting" => "referencedFeature",
                _ => continue,
            };
            return match g.feature_reference(r, key)? {
                Target::Symbolic(s) => Some(reference_path_name(s).to_string()),
                Target::Local(t) => {
                    if key == "referencedFeature"
                        && crate::json::naming::reference_names_feature_target(ty(i), membership)
                    {
                        if let Some(&last) = owned_rels(t)
                            .iter()
                            .rev()
                            .find(|&&r| ty(r) == "FeatureChaining")
                        {
                            return match g.chaining_feature(last)? {
                                Target::Local(t) => names[t].clone(),
                                Target::External(id) => external_name(id),
                                Target::Symbolic(_) => None,
                            };
                        }
                    }
                    names[t].clone()
                }
                Target::External(s) => external_name(s),
            };
        }
        None
    };
    loop {
        let mut changed = false;
        for i in 0..n {
            if names[i].is_some() || ty(i).ends_with("Membership") {
                continue;
            }
            if let Some(name) = effective(i, &names) {
                names[i] = Some(name);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // Roots: elements owned by nothing in the payload.
    let mut owned: vec::BitSet = vec::BitSet::new(n);
    for i in 0..n {
        for &r in owned_rels(i) {
            owned.set(r);
        }
        for &k in owned_elems(i) {
            owned.set(k);
        }
    }

    let mut derived: Vec<Option<Uuid>> = vec![None; n];
    // The chain namespace: the parent's payload id when verifying
    // (`derive_ids` — divergence must not cascade), the parent's
    // computed/exception id when assigning (`assign_ids` — the payload
    // carries placeholders).
    let final_of = |k: usize, derived: &Vec<Option<Uuid>>| -> Result<Uuid, IdError> {
        match finals {
            Some(exceptions) => exceptions
                .get(&k)
                .copied()
                .or(derived[k])
                .ok_or(IdError::NoIdentity(k)),
            None => g.uuid(k),
        }
    };
    let mut paths = Trail::new(n, keys);
    let mut stack: Vec<usize> = (0..n).filter(|&i| !owned.get(i)).collect();
    for &root in &stack {
        paths.seed(root);
    }
    let mut visited = vec::BitSet::new(n);
    while let Some(owner) = stack.pop() {
        if visited.get(owner) {
            continue;
        }
        visited.set(owner);
        let owner_ns = final_of(owner, &derived)?;
        let mut used: HashSet<String> = HashSet::new();
        for (i, &rel) in owned_rels(owner).iter().enumerate() {
            let kids = owned_elems(rel);
            let membership = ty(rel).ends_with("Membership");
            // This structural role cannot reuse a legacy argument's r1/e0
            // identity or acquire the instantiated type's effective name.
            if ty(owner) == "ConstructorExpression"
                && ty(rel) == "ReturnParameterMembership"
                && kids.len() == 1
                && ty(kids[0]) == "Feature"
            {
                derived[rel] = Some(Uuid::new_v5(&owner_ns, b"result"));
                paths.extend(rel, owner, "result");
                let rel_ns = final_of(rel, &derived)?;
                derived[kids[0]] = Some(Uuid::new_v5(&rel_ns, b"e0"));
                paths.extend(kids[0], rel, "e0");
                stack.extend([rel, kids[0]]);
                continue;
            }
            // A single-member membership whose member has an id-name
            // chains **past the membership**: the member
            // takes the owner-scope named segment, and the membership
            // is named by its member — neither references the ordinal,
            // so member insertion cannot disturb named siblings.
            // Owner-scope collisions (duplicate member names, aliases)
            // drop the pair back to the positional chain.
            if membership && kids.len() == 1 {
                if let Some(name) = &names[kids[0]] {
                    let named = format!("::{}", escape_name(name));
                    if used.insert(named.clone()) {
                        let kid = kids[0];
                        derived[kid] = Some(Uuid::new_v5(&owner_ns, named.as_bytes()));
                        paths.extend(kid, owner, &named);
                        stack.push(kid);
                        let kid_ns = final_of(kid, &derived)?;
                        derived[rel] = Some(Uuid::new_v5(&kid_ns, b"m"));
                        paths.extend(rel, kid, "m");
                        stack.push(rel);
                        continue;
                    }
                }
            }
            let mut seg = format!("r{i}");
            if kids.is_empty() && ty(rel) == "Membership" {
                if let Some(name) = g.member_name(rel) {
                    let named = format!("::{}", escape_name(name));
                    if used.insert(named.clone()) {
                        seg = named;
                    }
                }
            }
            derived[rel] = Some(Uuid::new_v5(&owner_ns, seg.as_bytes()));
            paths.extend(rel, owner, &seg);
            // A relationship can own relationships of its own
            // (annotations, filters) — it is an owner in its own right.
            stack.push(rel);
            let rel_ns = final_of(rel, &derived)?;
            let mut kid_used: HashSet<String> = HashSet::new();
            for (j, &kid) in kids.iter().enumerate() {
                let mut kseg = format!("e{j}");
                if membership {
                    if let Some(name) = &names[kid] {
                        let named = format!("::{}", escape_name(name));
                        if kid_used.insert(named.clone()) {
                            kseg = named;
                        }
                    }
                }
                derived[kid] = Some(Uuid::new_v5(&rel_ns, kseg.as_bytes()));
                paths.extend(kid, rel, &kseg);
                stack.push(kid);
            }
        }
    }
    Ok((derived, paths.finish(n)))
}

/// Tiny fixed-size bit set (no dependency).
mod vec {
    pub struct BitSet(Vec<u64>);
    impl BitSet {
        pub fn new(n: usize) -> Self {
            Self(vec![0; n.div_ceil(64)])
        }
        pub fn set(&mut self, i: usize) {
            self.0[i / 64] |= 1 << (i % 64);
        }
        pub fn get(&self, i: usize) -> bool {
            self.0[i / 64] >> (i % 64) & 1 != 0
        }
    }
}

#[cfg(test)]
mod path_key_tests {
    use super::*;

    #[test]
    fn equal_chains_have_one_key_and_spell_as_their_segments() {
        let mut keys = PathKeys::new();
        let a = keys.child(PathKeys::ROOT, "::P");
        let b = keys.child(a, "r0");
        let c = keys.child(b, "e0");
        let again = keys.child(PathKeys::ROOT, "::P");
        assert_eq!(keys.child(again, "r0"), b);
        assert_ne!(keys.child(a, "r1"), b);
        assert_eq!(keys.find_child(b, "e0"), Some(c));
        assert_eq!(keys.find_child(b, "e1"), None);
        assert_eq!(keys.spell(PathKeys::ROOT), "");
        assert_eq!(keys.spell(a), "::P");
        assert_eq!(keys.spell(c), "::P/r0/e0");
        assert_eq!(keys.parent(c), Some(b));
        assert_eq!(keys.parent(a), Some(PathKeys::ROOT));
        assert_eq!(keys.parent(PathKeys::ROOT), None);
        assert_eq!(keys.segment(c), Some("e0"));
        assert_eq!(keys.segment(PathKeys::ROOT), None);
    }

    #[test]
    fn a_chain_moved_under_a_prefix_is_the_prefix_and_then_its_segments() {
        let mut keys = PathKeys::new();
        let prefix = keys.child(PathKeys::ROOT, "::P");
        let x = keys.child(PathKeys::ROOT, "r0");
        let y = keys.child(x, "e0");
        let mut memo = HashMap::new();
        // The deeper chain first: the chain before it is moved on the way.
        let moved = keys.rebase(y, prefix, &mut memo);
        assert_eq!(keys.spell(moved), "::P/r0/e0");
        assert_eq!(
            memo.get(&x).map(|&k| keys.spell(k)).as_deref(),
            Some("::P/r0")
        );
        let before = keys.parent(moved).unwrap();
        assert_eq!(keys.rebase(x, prefix, &mut memo), before);
        assert_eq!(keys.rebase(PathKeys::ROOT, prefix, &mut memo), prefix);
        // A chain thousands of segments long moves without recursing.
        let mut deep = PathKeys::ROOT;
        for _ in 0..100_000 {
            deep = keys.child(deep, "e0");
        }
        let moved = keys.rebase(deep, prefix, &mut HashMap::new());
        assert_eq!(keys.spell(moved).len(), "::P".len() + 3 * 100_000);
    }
}
