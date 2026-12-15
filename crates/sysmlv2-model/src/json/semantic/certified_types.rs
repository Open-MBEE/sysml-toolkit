//! Conditional implementation capabilities, separate from the normative catalog.
use super::PropertyError;
use crate::metaclass::is_a;
use crate::{
    json::{
        ClosurePolicy, DerivedValue, ElementRef, FeatureTypeIssue, FeatureTypeReport, Reference,
        ResolvedModel, implied::SupportedImpliedSpecializations,
        semantic_ownership::SemanticOwnership,
    },
    layered::Revision,
    semantic_catalog,
};
use std::sync::Arc;

/// A declaration can be attempted by the checked reader under the indicated
/// policy. This is implementation capability metadata, never a promise that all
/// receivers succeed or a replacement for the normative declaration catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConditionalPropertyCapability {
    pub declaration: &'static str,
    pub requires_full_closure: bool,
}

/// Conditional proof capability for an exact effective declaration identity.
/// This accessor does not change static `derives` fidelity. SDKs should attempt `property`
/// and handle its explicit errors, not treat this metadata as certification.
pub fn conditional_property_capability(declaration: &str) -> Option<ConditionalPropertyCapability> {
    let declaration = match declaration {
        "Systems-DefinitionAndUsage-Usage-mayTimeVary" => {
            "Systems-DefinitionAndUsage-Usage-mayTimeVary"
        }
        "Systems-DefinitionAndUsage-Definition-usage" => {
            "Systems-DefinitionAndUsage-Definition-usage"
        }
        "Systems-DefinitionAndUsage-Definition-directedUsage" => {
            "Systems-DefinitionAndUsage-Definition-directedUsage"
        }
        "Systems-DefinitionAndUsage-Usage-usage" => "Systems-DefinitionAndUsage-Usage-usage",
        "Systems-DefinitionAndUsage-Usage-directedUsage" => {
            "Systems-DefinitionAndUsage-Usage-directedUsage"
        }
        "Core-Types-Type-input" => "Core-Types-Type-input",
        "Core-Types-Type-feature" => "Core-Types-Type-feature",
        "Core-Types-Type-featureMembership" => "Core-Types-Type-featureMembership",
        "Core-Types-Type-inheritedMembership" => "Core-Types-Type-inheritedMembership",
        "Core-Types-Type-inheritedFeature" => "Core-Types-Type-inheritedFeature",
        "Core-Types-Type-output" => "Core-Types-Type-output",
        "Core-Types-Type-directedFeature" => "Core-Types-Type-directedFeature",
        "Core-Types-Type-endFeature" => "Core-Types-Type-endFeature",
        "Kernel-Functions-Function-result" => "Kernel-Functions-Function-result",
        "Kernel-Functions-Expression-result" => "Kernel-Functions-Expression-result",
        "Kernel-Expressions-InstantiationExpression-instantiatedType" => {
            "Kernel-Expressions-InstantiationExpression-instantiatedType"
        }
        "Kernel-Expressions-InstantiationExpression-argument" => {
            "Kernel-Expressions-InstantiationExpression-argument"
        }
        "Systems-DefinitionAndUsage-Usage-definition" => {
            "Systems-DefinitionAndUsage-Usage-definition"
        }
        "Systems-Attributes-AttributeUsage-attributeDefinition" => {
            "Systems-Attributes-AttributeUsage-attributeDefinition"
        }
        "Systems-Occurrences-OccurrenceUsage-occurrenceDefinition" => {
            "Systems-Occurrences-OccurrenceUsage-occurrenceDefinition"
        }
        "Systems-Items-ItemUsage-itemDefinition" => "Systems-Items-ItemUsage-itemDefinition",
        "Systems-Parts-PartUsage-partDefinition" => "Systems-Parts-PartUsage-partDefinition",
        "Systems-Ports-PortUsage-portDefinition" => "Systems-Ports-PortUsage-portDefinition",
        "Systems-Connections-ConnectionUsage-connectionDefinition" => {
            "Systems-Connections-ConnectionUsage-connectionDefinition"
        }
        "Systems-Interfaces-InterfaceUsage-interfaceDefinition" => {
            "Systems-Interfaces-InterfaceUsage-interfaceDefinition"
        }
        "Core-Features-Feature-type" => "Core-Features-Feature-type",
        "Kernel-Behaviors-Step-behavior" => "Kernel-Behaviors-Step-behavior",
        "Kernel-Functions-Expression-function" => "Kernel-Functions-Expression-function",
        "Kernel-Connectors-Connector-connectorEnd" => "Kernel-Connectors-Connector-connectorEnd",
        "Kernel-Connectors-Connector-relatedFeature" => {
            "Kernel-Connectors-Connector-relatedFeature"
        }
        "Kernel-Connectors-Connector-sourceFeature" => "Kernel-Connectors-Connector-sourceFeature",
        "Kernel-Connectors-Connector-targetFeature" => "Kernel-Connectors-Connector-targetFeature",
        "Kernel-Interactions-Flow-payloadType" => "Kernel-Interactions-Flow-payloadType",
        "Systems-Actions-AcceptActionUsage-payloadParameter" => {
            "Systems-Actions-AcceptActionUsage-payloadParameter"
        }
        "Systems-Requirements-RequirementUsage-subjectParameter" => {
            "Systems-Requirements-RequirementUsage-subjectParameter"
        }
        "Systems-Requirements-RequirementDefinition-subjectParameter" => {
            "Systems-Requirements-RequirementDefinition-subjectParameter"
        }
        "Systems-Cases-CaseUsage-subjectParameter" => "Systems-Cases-CaseUsage-subjectParameter",
        "Systems-Cases-CaseDefinition-subjectParameter" => {
            "Systems-Cases-CaseDefinition-subjectParameter"
        }
        "Systems-Requirements-RequirementUsage-requirementDefinition" => {
            "Systems-Requirements-RequirementUsage-requirementDefinition"
        }
        "Systems-Requirements-SatisfyRequirementUsage-satisfyingFeature" => {
            "Systems-Requirements-SatisfyRequirementUsage-satisfyingFeature"
        }
        "Kernel-Behaviors-Step-parameter" => "Kernel-Behaviors-Step-parameter",
        "Kernel-Behaviors-Behavior-parameter" => "Kernel-Behaviors-Behavior-parameter",
        "Kernel-Associations-Association-associationEnd" => {
            "Kernel-Associations-Association-associationEnd"
        }
        "Systems-Connections-ConnectionDefinition-connectionEnd" => {
            "Systems-Connections-ConnectionDefinition-connectionEnd"
        }
        "Systems-Interfaces-InterfaceDefinition-interfaceEnd" => {
            "Systems-Interfaces-InterfaceDefinition-interfaceEnd"
        }
        "Kernel-Behaviors-Behavior-step" => "Kernel-Behaviors-Behavior-step",
        "Kernel-Interactions-Flow-flowEnd" => "Kernel-Interactions-Flow-flowEnd",
        "Kernel-Metadata-MetadataFeature-metaclass" => "Kernel-Metadata-MetadataFeature-metaclass",
        "Systems-Metadata-MetadataUsage-metadataDefinition" => {
            "Systems-Metadata-MetadataUsage-metadataDefinition"
        }
        "Systems-Occurrences-OccurrenceUsage-individualDefinition" => {
            "Systems-Occurrences-OccurrenceUsage-individualDefinition"
        }
        "Systems-Allocations-AllocationDefinition-allocation" => {
            "Systems-Allocations-AllocationDefinition-allocation"
        }
        "Systems-Allocations-AllocationUsage-allocationDefinition" => {
            "Systems-Allocations-AllocationUsage-allocationDefinition"
        }
        "Systems-Requirements-ConcernUsage-concernDefinition" => {
            "Systems-Requirements-ConcernUsage-concernDefinition"
        }
        "Systems-Views-RenderingUsage-renderingDefinition" => {
            "Systems-Views-RenderingUsage-renderingDefinition"
        }
        "Systems-Views-ViewDefinition-view" => "Systems-Views-ViewDefinition-view",
        "Systems-Requirements-RequirementUsage-actorParameter" => {
            "Systems-Requirements-RequirementUsage-actorParameter"
        }
        "Systems-Requirements-RequirementDefinition-actorParameter" => {
            "Systems-Requirements-RequirementDefinition-actorParameter"
        }
        "Systems-Cases-CaseUsage-actorParameter" => "Systems-Cases-CaseUsage-actorParameter",
        "Systems-Cases-CaseDefinition-actorParameter" => {
            "Systems-Cases-CaseDefinition-actorParameter"
        }
        "Systems-Requirements-RequirementUsage-stakeholderParameter" => {
            "Systems-Requirements-RequirementUsage-stakeholderParameter"
        }
        "Systems-Requirements-RequirementDefinition-stakeholderParameter" => {
            "Systems-Requirements-RequirementDefinition-stakeholderParameter"
        }
        "Systems-Requirements-RequirementUsage-framedConcern" => {
            "Systems-Requirements-RequirementUsage-framedConcern"
        }
        "Systems-Requirements-RequirementDefinition-framedConcern" => {
            "Systems-Requirements-RequirementDefinition-framedConcern"
        }
        "Systems-Cases-CaseUsage-objectiveRequirement" => {
            "Systems-Cases-CaseUsage-objectiveRequirement"
        }
        "Systems-Cases-CaseDefinition-objectiveRequirement" => {
            "Systems-Cases-CaseDefinition-objectiveRequirement"
        }
        "Systems-AnalysisCases-AnalysisCaseUsage-resultExpression" => {
            "Systems-AnalysisCases-AnalysisCaseUsage-resultExpression"
        }
        "Systems-AnalysisCases-AnalysisCaseDefinition-resultExpression" => {
            "Systems-AnalysisCases-AnalysisCaseDefinition-resultExpression"
        }
        "Kernel-Functions-Function-expression" => "Kernel-Functions-Function-expression",
        "Kernel-Associations-Association-relatedType" => {
            "Kernel-Associations-Association-relatedType"
        }
        "Kernel-Associations-Association-sourceType" => {
            "Kernel-Associations-Association-sourceType"
        }
        "Kernel-Associations-Association-targetType" => {
            "Kernel-Associations-Association-targetType"
        }
        "Systems-Actions-ActionUsage-actionDefinition" => {
            "Systems-Actions-ActionUsage-actionDefinition"
        }
        "Systems-States-StateUsage-stateDefinition" => "Systems-States-StateUsage-stateDefinition",
        "Systems-Calculations-CalculationUsage-calculationDefinition" => {
            "Systems-Calculations-CalculationUsage-calculationDefinition"
        }
        "Systems-Cases-CaseUsage-caseDefinition" => "Systems-Cases-CaseUsage-caseDefinition",
        "Systems-AnalysisCases-AnalysisCaseUsage-analysisCaseDefinition" => {
            "Systems-AnalysisCases-AnalysisCaseUsage-analysisCaseDefinition"
        }
        "Systems-VerificationCases-VerificationCaseUsage-verificationCaseDefinition" => {
            "Systems-VerificationCases-VerificationCaseUsage-verificationCaseDefinition"
        }
        "Systems-UseCases-UseCaseUsage-useCaseDefinition" => {
            "Systems-UseCases-UseCaseUsage-useCaseDefinition"
        }
        "Systems-Flows-FlowUsage-flowDefinition" => "Systems-Flows-FlowUsage-flowDefinition",
        "Kernel-Interactions-Flow-interaction" => "Kernel-Interactions-Flow-interaction",
        "Systems-Enumerations-EnumerationUsage-enumerationDefinition" => {
            "Systems-Enumerations-EnumerationUsage-enumerationDefinition"
        }
        "Systems-Constraints-ConstraintUsage-constraintDefinition" => {
            "Systems-Constraints-ConstraintUsage-constraintDefinition"
        }
        "Systems-Views-ViewpointUsage-viewpointDefinition" => {
            "Systems-Views-ViewpointUsage-viewpointDefinition"
        }
        "Systems-Actions-ActionDefinition-action" => "Systems-Actions-ActionDefinition-action",
        "Systems-States-StateDefinition-state" => "Systems-States-StateDefinition-state",
        "Systems-Calculations-CalculationDefinition-calculation" => {
            "Systems-Calculations-CalculationDefinition-calculation"
        }
        "Systems-Views-ViewUsage-viewDefinition" => "Systems-Views-ViewUsage-viewDefinition",
        "Kernel-Interactions-Flow-sourceOutputFeature" => {
            "Kernel-Interactions-Flow-sourceOutputFeature"
        }
        "Kernel-Interactions-Flow-targetInputFeature" => {
            "Kernel-Interactions-Flow-targetInputFeature"
        }
        "Systems-Views-ViewUsage-viewRendering" => "Systems-Views-ViewUsage-viewRendering",
        "Systems-Views-ViewDefinition-viewRendering" => {
            "Systems-Views-ViewDefinition-viewRendering"
        }
        "Systems-Views-ViewpointUsage-viewpointStakeholder" => {
            "Systems-Views-ViewpointUsage-viewpointStakeholder"
        }
        "Systems-Views-ViewpointDefinition-viewpointStakeholder" => {
            "Systems-Views-ViewpointDefinition-viewpointStakeholder"
        }
        _ => return None,
    };
    Some(ConditionalPropertyCapability {
        declaration,
        requires_full_closure: true,
    })
}

/// The declarations read over a receiver's certified member lists (its
/// ends, directed features or feature memberships) or through one of its
/// members' own structure: attempted on the receiver kinds whose member
/// lists are certified, like the Type sequences.
fn member_structure_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Kernel-Connectors-Connector-connectorEnd"
            | "Kernel-Connectors-Connector-relatedFeature"
            | "Kernel-Connectors-Connector-sourceFeature"
            | "Kernel-Connectors-Connector-targetFeature"
            | "Kernel-Interactions-Flow-payloadType"
            | "Systems-Actions-AcceptActionUsage-payloadParameter"
            | "Systems-Requirements-SatisfyRequirementUsage-satisfyingFeature"
    ) || subject_parameter_capability(declaration)
        || membership_selection(declaration).is_some()
        || association_type_capability(declaration)
        || flow_end_position(declaration).is_some()
        || view_rendering_capability(declaration)
        || viewpoint_stakeholder_capability(declaration)
}
/// `Flow::sourceOutputFeature` and `Flow::targetInputFeature`: the first
/// owned feature of the flow's first and second certified connector end
/// (`deriveFlowSourceOutputFeature`, `deriveFlowTargetInputFeature`), by
/// the position of the end read.
fn flow_end_position(declaration: &str) -> Option<usize> {
    match declaration {
        "Kernel-Interactions-Flow-sourceOutputFeature" => Some(0),
        "Kernel-Interactions-Flow-targetInputFeature" => Some(1),
        _ => None,
    }
}
/// A view's `viewRendering`: the rendering its first
/// ViewRenderingMembership references, selected from the certified feature
/// memberships, the inherited ones included.
fn view_rendering_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Systems-Views-ViewUsage-viewRendering" | "Systems-Views-ViewDefinition-viewRendering"
    )
}
/// A viewpoint's `viewpointStakeholder`: the stakeholder parameters of its
/// framed concerns
/// (`framedConcern.featureMembership->selectByKind(StakeholderMembership)
/// .ownedStakeholderParameter`), each concern's read from its own
/// certified feature memberships.
fn viewpoint_stakeholder_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Systems-Views-ViewpointUsage-viewpointStakeholder"
            | "Systems-Views-ViewpointDefinition-viewpointStakeholder"
    )
}
/// The declarations that select, by kind, from one of the receiver's
/// certified member lists: the list's declaration and the kind selected.
/// A definition's or usage's `usage` and `directedUsage` are its features
/// and directed features that are usages, `Behavior::step` the features
/// that are steps (`deriveBehaviorStep`), `Flow::flowEnd` the connector
/// ends that are flow ends, and a view, allocation, action, state or
/// calculation definition's `view`, `allocation`, `action`, `state` or
/// `calculation` the usages of that kind among its features, and a
/// function's `expression` the expressions among them.
fn kind_selection(declaration: &str) -> Option<(&'static str, &'static str)> {
    Some(match declaration {
        "Systems-DefinitionAndUsage-Definition-usage"
        | "Systems-DefinitionAndUsage-Usage-usage" => ("Core-Types-Type-feature", "Usage"),
        "Systems-DefinitionAndUsage-Definition-directedUsage"
        | "Systems-DefinitionAndUsage-Usage-directedUsage" => {
            ("Core-Types-Type-directedFeature", "Usage")
        }
        "Kernel-Behaviors-Behavior-step" => ("Core-Types-Type-feature", "Step"),
        "Kernel-Interactions-Flow-flowEnd" => {
            ("Kernel-Connectors-Connector-connectorEnd", "FlowEnd")
        }
        "Systems-Views-ViewDefinition-view" => ("Core-Types-Type-feature", "ViewUsage"),
        "Systems-Allocations-AllocationDefinition-allocation" => {
            ("Core-Types-Type-feature", "AllocationUsage")
        }
        "Systems-Actions-ActionDefinition-action" => ("Core-Types-Type-feature", "ActionUsage"),
        "Systems-States-StateDefinition-state" => ("Core-Types-Type-feature", "StateUsage"),
        "Systems-Calculations-CalculationDefinition-calculation" => {
            ("Core-Types-Type-feature", "CalculationUsage")
        }
        "Kernel-Functions-Function-expression" => ("Core-Types-Type-feature", "Expression"),
        _ => return None,
    })
}
/// `Step::parameter` and `Behavior::parameter`, each of which redefines
/// `Type::directedFeature`: the parameters of a step or a behavior are its
/// certified directed features.
fn parameter_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Kernel-Behaviors-Step-parameter" | "Kernel-Behaviors-Behavior-parameter"
    )
}
/// The ends of an association, each of which redefines the end features of
/// the one before: `Association::associationEnd` redefines
/// `Type::endFeature`, `ConnectionDefinition::connectionEnd` redefines
/// that, and `InterfaceDefinition::interfaceEnd` redefines that. Each is
/// the receiver's certified end features, every one of which must be of
/// the kind the declaration names.
fn association_end_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Kernel-Associations-Association-associationEnd"
            | "Systems-Connections-ConnectionDefinition-connectionEnd"
            | "Systems-Interfaces-InterfaceDefinition-interfaceEnd"
    )
}
/// The declarations that select, by the kind of membership that owns
/// them, from the receiver's certified feature memberships, the inherited
/// ones included: the membership kind, and whether the property is the
/// first such member alone. A requirement's or case's actor and
/// stakeholder parameters and a requirement's framed concerns are every
/// such member (`featureMembership->selectByKind(ActorMembership)
/// .ownedActorParameter` and its like); a case's objective and an analysis
/// case's result expression are the first, the receiver's own before an
/// inherited one.
fn membership_selection(declaration: &str) -> Option<(&'static str, bool)> {
    Some(match declaration {
        "Systems-Requirements-RequirementUsage-actorParameter"
        | "Systems-Requirements-RequirementDefinition-actorParameter"
        | "Systems-Cases-CaseUsage-actorParameter"
        | "Systems-Cases-CaseDefinition-actorParameter" => ("ActorMembership", false),
        "Systems-Requirements-RequirementUsage-stakeholderParameter"
        | "Systems-Requirements-RequirementDefinition-stakeholderParameter" => {
            ("StakeholderMembership", false)
        }
        "Systems-Requirements-RequirementUsage-framedConcern"
        | "Systems-Requirements-RequirementDefinition-framedConcern" => {
            ("FramedConcernMembership", false)
        }
        "Systems-Cases-CaseUsage-objectiveRequirement"
        | "Systems-Cases-CaseDefinition-objectiveRequirement" => ("ObjectiveMembership", true),
        "Systems-AnalysisCases-AnalysisCaseUsage-resultExpression"
        | "Systems-AnalysisCases-AnalysisCaseDefinition-resultExpression" => {
            ("ResultExpressionMembership", true)
        }
        _ => return None,
    })
}
/// The membership selections whose declaration subsets a list of the
/// receiver's own members: a requirement's framed concerns subset its
/// required constraints, and an analysis case's result expression its owned
/// features.
fn owned_selection(declaration: &str) -> bool {
    matches!(
        declaration,
        "Systems-Requirements-RequirementUsage-framedConcern"
            | "Systems-Requirements-RequirementDefinition-framedConcern"
            | "Systems-AnalysisCases-AnalysisCaseUsage-resultExpression"
            | "Systems-AnalysisCases-AnalysisCaseDefinition-resultExpression"
    )
}
/// `Association::relatedType` and the source and target types selected
/// from it: the types of the association's ends, in end order.
pub(super) fn association_type_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Kernel-Associations-Association-relatedType"
            | "Kernel-Associations-Association-sourceType"
            | "Kernel-Associations-Association-targetType"
    )
}
fn subject_parameter_capability(declaration: &str) -> bool {
    matches!(
        declaration,
        "Systems-Requirements-RequirementUsage-subjectParameter"
            | "Systems-Requirements-RequirementDefinition-subjectParameter"
            | "Systems-Cases-CaseUsage-subjectParameter"
            | "Systems-Cases-CaseDefinition-subjectParameter"
    )
}

/// Why a property read through a member's own structure could not be
/// certified: what the structure lacks, named so a caller can tell a
/// connector with no second end from an end that references nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FeatureStructureIssue {
    /// The end at `position` (in end order, from 0) owns several
    /// ReferenceSubsettings, so it references no one feature.
    AmbiguousEndReference { position: usize },
    /// The subject parameter owns no FeatureValue that binds it.
    SubjectWithoutValue,
    /// The subject parameter's value is not a feature reference expression.
    ValueNotFeatureReference,
    /// The feature reference expression names no referent feature.
    ReferentMissing,
    /// A relationship row of the structure is not consistently owned.
    InvalidRelationship,
}
/// The lists derived from an element's owned relationships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OwnedList {
    /// `Element::ownedElement`: `ownedRelationship.ownedRelatedElement`.
    Elements,
    /// `Namespace::ownedMembership`: the owned relationships that are
    /// memberships.
    Memberships,
    /// `Namespace::ownedMember`: the member elements of the owned
    /// memberships that are owning memberships.
    Members,
    /// `Type::ownedFeatureMembership`: the owned memberships that are
    /// feature memberships.
    FeatureMemberships,
    /// `Type::ownedFeature`: the member features of the owned feature
    /// memberships.
    Features,
}
impl OwnedList {
    /// The kind of owned relationship the list is read over.
    fn row_kind(self) -> &'static str {
        match self {
            Self::Elements => "Relationship",
            Self::Memberships => "Membership",
            Self::Members => "OwningMembership",
            Self::FeatureMemberships | Self::Features => "FeatureMembership",
        }
    }
    pub(super) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ownedElement" => Self::Elements,
            "ownedMembership" => Self::Memberships,
            "ownedMember" => Self::Members,
            "ownedFeatureMembership" => Self::FeatureMemberships,
            "ownedFeature" => Self::Features,
            _ => return None,
        })
    }
}
fn same_arc<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// Private query snapshot. Every semantic input that can change proof results
/// without changing rows must participate in the freshness check.
pub(in crate::json) struct Stamp {
    publication: crate::json::publication::Revision,
    rows: Revision,
    len: usize,
    explicit: usize,
    library: usize,
    ownership: Option<Arc<SemanticOwnership>>,
    metadata: Option<Arc<()>>,
    retained: Option<Arc<SupportedImpliedSpecializations>>,
    metadata_incomplete: bool,
    lookup_incomplete: bool,
    ready: bool,
    positional_ready: bool,
    policy: Option<ClosurePolicy>,
}
impl Stamp {
    pub(in crate::json) fn capture(r: &mut ResolvedModel) -> Self {
        let mut stamp = Self::capture_builder(&mut r.b);
        stamp.policy = Some(r.closure_policy());
        stamp
    }
    pub(in crate::json) fn capture_builder(b: &mut crate::json::Builder) -> Self {
        Self {
            publication: b.publication.revision(),
            rows: b.elements.observe_revision(),
            len: b.elements.len(),
            explicit: b.explicit_len(),
            library: b.lib_boundary,
            ownership: b.semantic_ownership.clone(),
            metadata: b.metadata_association_generation.clone(),
            retained: b.supported_implied.clone(),
            metadata_incomplete: b.metadata_associations_incomplete,
            lookup_incomplete: b.recorded_lookup_incomplete,
            ready: b.semantic_ready,
            positional_ready: b.positional_redefinitions.is_some(),
            policy: None,
        }
    }
    pub(in crate::json) fn current(&self, r: &ResolvedModel) -> bool {
        self.current_builder(&r.b)
            && self
                .policy
                .is_none_or(|policy| policy == r.closure_policy())
    }
    pub(in crate::json) fn current_builder(&self, b: &crate::json::Builder) -> bool {
        !b.positional_planning
            && self.publication.same_as(&b.publication.revision())
            && b.elements.revision().is_some_and(|v| self.rows.same_as(v))
            && self.len == b.elements.len()
            && self.explicit == b.explicit_len()
            && self.library == b.lib_boundary
            && same_arc(&self.ownership, &b.semantic_ownership)
            && same_arc(&self.metadata, &b.metadata_association_generation)
            && same_arc(&self.retained, &b.supported_implied)
            && self.metadata_incomplete == b.metadata_associations_incomplete
            && self.lookup_incomplete == b.recorded_lookup_incomplete
            && self.ready == b.semantic_ready
            && self.positional_ready == b.positional_redefinitions.is_some()
    }
}
/// The receivers whose type reports or variability verdicts a row keeps at
/// most; past it the table starts over, so a long-lived model's row stays
/// bounded.
const KEPT_RECEIVERS: usize = 2048;
/// The receivers whose type features — the larger certificate, a dozen
/// element lists each — a row keeps at most.
const KEPT_FEATURES: usize = 256;
/// The certificates a sequence of checked reads shares: each receiver's
/// complete type report, type features and usage-variability verdict, all
/// made at the model state `stamp` records — one stale stamp stales them
/// all — and the namespace row; a work allowance runs over the reads of
/// one row, or of one public read (see [`ResolvedModel::property`]).
#[derive(Default)]
pub(in crate::json) struct CheckedRow {
    namespaces: crate::json::operations::namespaces::NamespaceRow,
    /// The state the kept certificates were made at; `None` while none are.
    stamp: Option<Stamp>,
    /// The certificates by receiver row.
    cached: crate::layered::IdMap<usize, FeatureTypeReport>,
    features: crate::layered::IdMap<usize, crate::json::TypeFeatures>,
    variability: crate::layered::IdMap<usize, Result<bool, crate::json::UsageVariabilityIssue>>,
    steps: usize,
}
#[cfg(test)]
thread_local! {
    static CERTIFICATES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
/// How many type reports, type features and variability verdicts rows have
/// made on this thread.
#[cfg(test)]
pub(in crate::json) fn certificates_made() -> usize {
    CERTIFICATES.with(|c| c.get())
}
fn note_certificate() {
    #[cfg(test)]
    CERTIFICATES.with(|c| c.set(c.get() + 1));
}
impl CheckedRow {
    /// Begin a public read on a kept row: its certificates stay, its work
    /// allowance starts over.
    pub(in crate::json) fn begin(&mut self) {
        self.steps = 0;
    }
    /// Drop every kept certificate unless the model is still at the state
    /// they were made at.
    fn keep_current(&mut self, r: &ResolvedModel) {
        if !self.stamp.as_ref().is_some_and(|stamp| stamp.current(r)) {
            self.cached.clear();
            self.features.clear();
            self.variability.clear();
            self.stamp = None;
        }
    }
    /// Stamp the row for a certificate made just now: the stamp it has when
    /// the making left the model where it was, else — the making planned
    /// or materialized something — a new one, and the earlier certificates
    /// go with the state they were made at.
    fn stamp_now(&mut self, r: &mut ResolvedModel) {
        if !self.stamp.as_ref().is_some_and(|stamp| stamp.current(r)) {
            self.cached.clear();
            self.features.clear();
            self.variability.clear();
            self.stamp = Some(Stamp::capture(r));
        }
    }
    /// `Usage::mayTimeVary` of `e` — `isVariable` reads the same verdict —
    /// from the kept verdict, else certified now and kept unless the
    /// allowance ran out on it; a read charges one step.
    fn usage_variability(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<bool, crate::json::UsageVariabilityIssue> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > crate::eval::MAX_STEPS {
            return Err(crate::json::UsageVariabilityIssue::WorkLimit);
        }
        self.keep_current(r);
        if let Some(&value) = self.variability.get(&e.0) {
            return value;
        }
        let report = r.usage_variability_report_with_budget(e, self.steps);
        self.steps = report.steps;
        if report.value != Err(crate::json::UsageVariabilityIssue::WorkLimit) {
            self.stamp_now(r);
            if self.variability.len() >= KEPT_RECEIVERS {
                self.variability.clear();
            }
            self.variability.insert(e.0, report.value);
            note_certificate();
        }
        report.value
    }
    pub(in crate::json) fn read_namespace(
        &mut self,
        r: &mut ResolvedModel,
        receiver: ElementRef,
        declaration: &'static str,
    ) -> Result<DerivedValue, PropertyError> {
        if crate::json::type_features::supported_root(r.element_type(receiver))
            && matches!(
                declaration,
                "Root-Namespaces-Namespace-membership" | "Root-Namespaces-Namespace-member"
            )
        {
            if r.closure_policy()
                != (ClosurePolicy::Closure {
                    include_implied: true,
                })
            {
                return Err(PropertyError::Approximate);
            }
            return self.read_features(r, receiver, declaration);
        }
        self.namespaces
            .property(r, receiver, declaration, &mut self.steps)
    }
    fn ensure_features(
        &mut self,
        r: &mut ResolvedModel,
        receiver: ElementRef,
    ) -> Result<(), crate::json::TypeInputIssue> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > crate::eval::MAX_STEPS {
            return Err(crate::json::TypeInputIssue::WorkLimit);
        }
        self.keep_current(r);
        if !self.features.contains_key(&receiver.0) {
            let report = r.type_feature_report_with_budget(receiver, self.steps);
            self.steps = report.steps;
            let projections = report.projections?;
            self.stamp_now(r);
            if self.features.len() >= KEPT_FEATURES {
                self.features.clear();
            }
            self.features.insert(receiver.0, projections);
            note_certificate();
        }
        Ok(())
    }
    fn read_features(
        &mut self,
        r: &mut ResolvedModel,
        receiver: ElementRef,
        declaration: &str,
    ) -> Result<DerivedValue, PropertyError> {
        let error = |issue| {
            if declaration == "Core-Types-Type-input" {
                PropertyError::IncompleteTypeInput(issue)
            } else {
                PropertyError::IncompleteTypeFeatures(issue)
            }
        };
        self.ensure_features(r, receiver).map_err(error)?;
        let p = self
            .features
            .get(&receiver.0)
            .expect("complete current certificate");
        let refs = match declaration {
            "Core-Types-Type-input" => &p.inputs,
            "Core-Types-Type-output" => &p.outputs,
            "Core-Types-Type-directedFeature" => &p.directed_features,
            "Core-Types-Type-endFeature" | "Kernel-Connectors-Connector-connectorEnd" => {
                &p.end_features
            }
            "Core-Types-Type-feature" => &p.features,
            "Core-Types-Type-featureMembership" => &p.feature_memberships,
            "Core-Types-Type-inheritedFeature" => &p.inherited_features,
            "Core-Types-Type-inheritedMembership" => &p.inherited_memberships,
            "Root-Namespaces-Namespace-membership" => {
                p.memberships.as_ref().map_err(|e| error(*e))?
            }
            "Root-Namespaces-Namespace-member" => p.members.as_ref().map_err(|e| error(*e))?,
            _ => unreachable!("audited Type sequence declaration"),
        };
        self.steps = self.steps.saturating_add(refs.len().saturating_mul(12));
        if self.steps > crate::eval::MAX_STEPS {
            return Err(error(crate::json::TypeInputIssue::WorkLimit));
        }
        Ok(DerivedValue::References(
            refs.iter().copied().map(Reference::Element).collect(),
        ))
    }
    fn charge(&mut self, amount: usize) -> Result<(), PropertyError> {
        self.steps = self.steps.saturating_add(amount);
        if self.steps > crate::eval::MAX_STEPS {
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::WorkLimit,
            ))
        } else {
            Ok(())
        }
    }
    /// An owned source endpoint uses local carrier evidence, not inheritance
    /// closure. Its work participates in the same strict-export row budget.
    pub(super) fn read_owned_source(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        effective: &semantic_catalog::PropertySpec,
    ) -> Option<Result<serde_json::Value, PropertyError>> {
        if effective.id == "Root-Elements-Element-ownedRelationship" {
            return Some(self.owned_relationships(r, e));
        }
        if matches!(
            effective.id,
            "Core-Features-Feature-isConstant" | "Core-Features-TypeFeaturing-featureOfType"
        ) {
            r.make_deferred_implied();
        }
        if effective.id == "Core-Features-Feature-isConstant" {
            if let Some(report) = r.canonical_end_constant_with_budget(e, self.steps) {
                self.steps = report.steps;
                return Some(
                    report
                        .value
                        .map(serde_json::Value::Bool)
                        .map_err(PropertyError::IncompleteUsageVariability),
                );
            }
        }
        if effective.id != "Core-Features-TypeFeaturing-featureOfType" {
            return None;
        }
        let source =
            crate::json::type_relations::type_featuring_source(&mut r.b, e.0, &mut self.steps);
        Some(if self.steps > crate::eval::MAX_STEPS {
            Err(PropertyError::NotComputed)
        } else {
            source
                .map(|id| serde_json::json!({"@id":id.to_string()}))
                .ok_or_else(|| {
                    PropertyError::InvalidValue("unproved TypeFeaturing source endpoint".into())
                })
        })
    }

    /// The relationships present in the published model are structural data.
    /// Reading them does not assert that every required implied family exists.
    fn owned_relationships(
        &mut self,
        r: &mut ResolvedModel,
        owner: ElementRef,
    ) -> Result<serde_json::Value, PropertyError> {
        let rows = self.checked_owned_relationships(r, owner)?;
        Ok(serde_json::Value::Array(
            rows.into_iter()
                .map(|relationship| {
                    serde_json::json!({"@id": r.element_id(relationship).to_string()})
                })
                .collect(),
        ))
    }

    pub(super) fn read(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        name: &str,
    ) -> Option<Result<DerivedValue, PropertyError>> {
        let (requested, effective) = semantic_catalog::property(r.element_type(e), name)?;
        let effective = effective?;
        self.read_declared(r, e, requested, effective)
    }
    pub(super) fn read_declared(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        requested: &semantic_catalog::PropertySpec,
        effective: &semantic_catalog::PropertySpec,
    ) -> Option<Result<DerivedValue, PropertyError>> {
        if matches!(
            effective.id,
            "Root-Namespaces-Namespace-importedMembership"
                | "Root-Namespaces-Namespace-membership"
                | "Root-Namespaces-Namespace-member"
        ) && (matches!(
            r.element_type(e),
            "Namespace" | "Package" | "LibraryPackage"
        ) || crate::json::type_features::supported_root(r.element_type(e)))
        {
            return Some(self.read_namespace(r, e, effective.id));
        }
        conditional_property_capability(effective.id)?;
        // New plain-Type capabilities do not change the established error
        // contract for unsupported subclasses. Type.input predates this domain
        // expansion and retains its existing typed qualification.
        if (effective.id.starts_with("Core-Types-Type-")
            || member_structure_capability(effective.id)
            || parameter_capability(effective.id)
            || association_end_capability(effective.id)
            || kind_selection(effective.id).is_some())
            && effective.id != "Core-Types-Type-input"
            && !crate::json::type_features::supported_root(r.element_type(e))
        {
            return None;
        }
        if matches!(
            effective.id,
            "Kernel-Functions-Expression-result"
                | "Kernel-Expressions-InstantiationExpression-instantiatedType"
        ) && (r.element_type(e) != "ConstructorExpression"
            || r.b.graph_format != crate::model::GraphFormat::CanonicalV3)
        {
            // Off a canonical constructor, the instantiated type stays
            // qualified and the result is the expression's own (written,
            // or generated by the result family) or the one it inherits.
            if effective.id == "Kernel-Functions-Expression-result"
                && r.element_type(e) != "ConstructorExpression"
            {
                // An expression that owns no result, of a kind whose result
                // no family generates — a literal or null expression, or
                // one written without a result — has the result it inherits.
                // An operator or invocation expression owns its result by
                // its grammar: where none is generated for it (the
                // library's own), the read stays qualified.
                let ty = r.element_type(e);
                if ty != "FeatureReferenceExpression"
                    && !crate::json::owned_results::generated_result_kind(ty)
                    && !r.writes_owned_result(e)
                {
                    return Some(self.returned_parameter(r, e, requested, effective));
                }
                return Some(self.owned_result(r, e, requested, effective));
            }
            return None;
        }
        Some(self.read_known(r, e, requested, effective))
    }
    /// The result parameter of a function, or of an expression that owns
    /// none: the first of the receiver's certified features that its owner
    /// holds through a ReturnParameterMembership, inherited ones included
    /// (`deriveFunctionResult` and `deriveExpressionResult` select it from
    /// the feature memberships, which list the features in this order).
    fn returned_parameter(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        requested: &semantic_catalog::PropertySpec,
        effective: &semantic_catalog::PropertySpec,
    ) -> Result<DerivedValue, PropertyError> {
        if r.closure_policy()
            != (ClosurePolicy::Closure {
                include_implied: true,
            })
        {
            return Err(PropertyError::Approximate);
        }
        r.make_deferred_implied();
        let incomplete = if effective.id == "Kernel-Functions-Function-result" {
            PropertyError::IncompleteFunctionResult
        } else {
            PropertyError::IncompleteTypeFeatures
        };
        self.ensure_features(r, e).map_err(incomplete)?;
        let features = &self
            .features
            .get(&e.0)
            .expect("complete current certificate")
            .features;
        self.steps = self.steps.saturating_add(features.len()).saturating_add(12);
        if self.steps > crate::eval::MAX_STEPS {
            return Err(incomplete(crate::json::TypeInputIssue::WorkLimit));
        }
        let result = features
            .iter()
            .copied()
            .find(|f| {
                r.b.elements[f.0]
                    .owning_relationship
                    .is_some_and(|m| is_a!(r.b.elements[m], "ReturnParameterMembership"))
            })
            .ok_or(PropertyError::MissingRequiredValue)?;
        validate_references(r, effective, &[result])?;
        validate_references(r, requested, &[result])?;
        Ok(DerivedValue::Reference(Reference::Element(result)))
    }
    /// `Expression::result` where the expression owns its result: the
    /// generated one once the result family published it, else a written
    /// one; qualified otherwise.
    fn owned_result(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        requested: &semantic_catalog::PropertySpec,
        effective: &semantic_catalog::PropertySpec,
    ) -> Result<DerivedValue, PropertyError> {
        if r.closure_policy()
            != (ClosurePolicy::Closure {
                include_implied: true,
            })
        {
            return Err(PropertyError::Approximate);
        }
        if r.b.ensure_semantic_graph() != crate::json::publication::Status::Ready {
            return Err(PropertyError::Approximate);
        }
        r.sync_semantic_publication();
        self.steps = self.steps.saturating_add(12);
        if self.steps > crate::eval::MAX_STEPS {
            return Err(PropertyError::Approximate);
        }
        let result = r
            .certified_owned_result(e)
            .ok_or(PropertyError::Approximate)?;
        validate_references(r, effective, &[result])?;
        validate_references(r, requested, &[result])?;
        Ok(DerivedValue::Reference(Reference::Element(result)))
    }

    fn read_known(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
        requested: &semantic_catalog::PropertySpec,
        effective: &semantic_catalog::PropertySpec,
    ) -> Result<DerivedValue, PropertyError> {
        if r.closure_policy()
            != (ClosurePolicy::Closure {
                include_implied: true,
            })
        {
            return Err(PropertyError::Approximate);
        }
        // These read the implied relationships without making them: a
        // deferred demand is met first, as for any derived read (the lists
        // have the semantic graph made before the row is taken, see
        // `ResolvedModel::property`).
        r.make_deferred_implied();
        if effective.id == "Systems-DefinitionAndUsage-Usage-mayTimeVary" {
            return self
                .usage_variability(r, e)
                .map(DerivedValue::Bool)
                .map_err(PropertyError::IncompleteUsageVariability);
        }
        if matches!(
            effective.id,
            "Kernel-Functions-Expression-result"
                | "Kernel-Expressions-InstantiationExpression-instantiatedType"
        ) {
            let report = r.constructor_selection_report_with_budget(e, self.steps);
            self.steps = report.steps.saturating_add(12);
            if self.steps > crate::eval::MAX_STEPS {
                return Err(PropertyError::IncompleteConstructorBindings(
                    crate::json::ConstructorBindingIssue::WorkLimit,
                ));
            }
            let selection = report
                .selection
                .map_err(PropertyError::IncompleteConstructorBindings)?;
            let selected = if effective.id == "Kernel-Functions-Expression-result" {
                selection.result
            } else {
                selection.instantiated_type
            };
            validate_references(r, effective, &[selected])?;
            validate_references(r, requested, &[selected])?;
            return Ok(DerivedValue::Reference(Reference::Element(selected)));
        }
        if effective.id == "Kernel-Functions-Function-result" {
            // Every kind of function, the calculation, constraint and
            // requirement definitions among them; a kind whose features
            // are not certified refuses there.
            return self.returned_parameter(r, e, requested, effective);
        }
        if parameter_capability(effective.id) || association_end_capability(effective.id) {
            let list = if parameter_capability(effective.id) {
                "Core-Types-Type-directedFeature"
            } else {
                "Core-Types-Type-endFeature"
            };
            let value = self.read_features(r, e, list)?;
            let handles = local_handles(&value);
            validate_references(r, effective, &handles)?;
            validate_references(r, requested, &handles)?;
            return Ok(value);
        }
        if let Some((list, kind)) = kind_selection(effective.id) {
            // These normative subsets filter the complete inherited sequence,
            // never an owned-only inventory or a member's separate type proof.
            let value = self.read_features(r, e, list)?;
            let handles: Vec<_> = local_handles(&value)
                .into_iter()
                .filter(|&member| r.is_kind(member, kind))
                .collect();
            validate_references(r, effective, &handles)?;
            validate_references(r, requested, &handles)?;
            return Ok(DerivedValue::References(
                handles.into_iter().map(Reference::Element).collect(),
            ));
        }
        if effective.id == "Kernel-Expressions-InstantiationExpression-argument" {
            if r.element_type(e) == "ConstructorExpression"
                && r.b.graph_format == crate::model::GraphFormat::CanonicalV3
            {
                let report = r.constructor_binding_report_with_budget(e, self.steps);
                self.steps = report.steps;
                let args = report
                    .arguments
                    .map_err(PropertyError::IncompleteConstructorBindings)?;
                self.steps = self
                    .steps
                    .saturating_add(args.bindings.len().saturating_mul(12));
                if self.steps > crate::eval::MAX_STEPS {
                    return Err(PropertyError::IncompleteConstructorBindings(
                        crate::json::ConstructorBindingIssue::WorkLimit,
                    ));
                }
                let refs: Vec<_> = args.bindings.into_iter().map(|b| b.value).collect();
                validate_references(r, effective, &refs)?;
                validate_references(r, requested, &refs)?;
                return Ok(DerivedValue::References(
                    refs.into_iter().map(Reference::Element).collect(),
                ));
            }
            if r.element_type(e) == "ConstructorExpression" {
                let refs = self.constructor_arguments(r, e)?;
                validate_references(r, effective, &refs)?;
                validate_references(r, requested, &refs)?;
                return Ok(DerivedValue::References(
                    refs.into_iter().map(Reference::Element).collect(),
                ));
            }
            // The arguments' positional redefinitions are the planner's
            // rows: the semantic graph is materialized first, as it is for
            // the owned relationships, so a first read does not refuse what
            // a later one answers.
            if r.b.ensure_semantic_graph() != crate::json::publication::Status::Ready {
                return Err(PropertyError::Approximate);
            }
            r.sync_semantic_publication();
            let report = r.invocation_binding_report_with_budget(e, self.steps);
            self.steps = report.steps;
            let args = report
                .arguments
                .map_err(PropertyError::IncompleteInvocationBindings)?;
            self.steps = self
                .steps
                .saturating_add(args.bindings.len().saturating_mul(12));
            if self.steps > crate::eval::MAX_STEPS {
                return Err(PropertyError::IncompleteInvocationBindings(
                    crate::json::InvocationBindingIssue::WorkLimit,
                ));
            }
            let refs: Vec<_> = args.bindings.into_iter().map(|b| b.value).collect();
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(DerivedValue::References(
                refs.into_iter().map(Reference::Element).collect(),
            ));
        }
        if effective.id == "Kernel-Connectors-Connector-connectorEnd" {
            let value = self.read_features(r, e, effective.id)?;
            let handles = local_handles(&value);
            validate_references(r, effective, &handles)?;
            validate_references(r, requested, &handles)?;
            return Ok(value);
        }
        if effective.id == "Kernel-Connectors-Connector-relatedFeature" {
            // `Connector::relatedFeature` (KerML `deriveConnectorRelatedFeature`):
            // the feature each end references, in end order, an end without
            // a reference contributing nothing; an ordered, non-unique
            // sequence, so nothing is deduplicated. A connector's
            // `relatedElement` reads here too.
            let mut refs: Vec<Reference> = Vec::new();
            for reference in self.related_features(r, e)?.into_iter().flatten() {
                refs.push(reference?);
            }
            validate_mixed_references(r, effective, &refs)?;
            validate_mixed_references(r, requested, &refs)?;
            return Ok(shaped(refs, requested));
        }
        if matches!(
            effective.id,
            "Kernel-Connectors-Connector-sourceFeature"
                | "Kernel-Connectors-Connector-targetFeature"
        ) {
            let mut related = self.related_features(r, e)?.into_iter();
            let refs: Vec<Reference> = if effective.name == "sourceFeature" {
                // The first end's feature; null when that end references
                // nothing.
                related.next().flatten().transpose()?.into_iter().collect()
            } else {
                // The later ends' features as an ordered set.
                let mut targets: Vec<Reference> = Vec::new();
                for reference in related.skip(1).flatten() {
                    let reference = reference?;
                    if !targets.contains(&reference) {
                        targets.push(reference);
                    }
                }
                targets
            };
            validate_mixed_references(r, effective, &refs)?;
            validate_mixed_references(r, requested, &refs)?;
            return Ok(shaped(refs, requested));
        }
        if effective.id == "Kernel-Interactions-Flow-payloadType" {
            let types = match self.payload_feature(r, e)? {
                Some(payload) => self.type_projection(r, payload)?,
                None => Vec::new(),
            };
            validate_references(r, effective, &types)?;
            validate_references(r, requested, &types)?;
            return Ok(DerivedValue::References(
                types.into_iter().map(Reference::Element).collect(),
            ));
        }
        if effective.id == "Systems-Actions-AcceptActionUsage-payloadParameter" {
            let value = self.read_features(r, e, "Core-Types-Type-directedFeature")?;
            let refs: Vec<_> = local_handles(&value).into_iter().take(1).collect();
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if subject_parameter_capability(effective.id) {
            let refs: Vec<_> = self.subject_parameter(r, e)?.into_iter().collect();
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if let Some((kind, first)) = membership_selection(effective.id) {
            let value = self.read_features(r, e, "Core-Types-Type-featureMembership")?;
            let memberships = local_handles(&value);
            self.charge(memberships.len())?;
            let selected: Vec<_> = memberships
                .into_iter()
                .filter(|&m| r.element_type(m) == kind)
                .take(if first { 1 } else { usize::MAX })
                .collect();
            if owned_selection(effective.id) {
                // The rule selects from the feature memberships, the
                // inherited ones included, while the property subsets a
                // list of the receiver's own members (`requiredConstraint`,
                // `ownedFeature`). Where the two readings differ, on a
                // selected member the receiver inherits, neither is
                // certified.
                let owned = &self
                    .features
                    .get(&e.0)
                    .expect("complete current certificate")
                    .owned_feature_memberships;
                if selected.iter().any(|m| !owned.contains(m)) {
                    return Err(PropertyError::Approximate);
                }
            }
            let refs: Vec<_> = selected
                .into_iter()
                .filter_map(|m| r.d_owned_member_element(m))
                .collect();
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if let Some(position) = flow_end_position(effective.id) {
            let value = self.read_features(r, e, "Kernel-Connectors-Connector-connectorEnd")?;
            let refs: Vec<ElementRef> = match local_handles(&value).get(position) {
                // The end's own features, in the order its checked owned
                // feature memberships hold them: the first, if any.
                Some(&end) => {
                    let rows = self.checked_owned_relationships(r, end)?;
                    self.charge(rows.len().saturating_add(1))?;
                    rows.into_iter()
                        .filter(|&m| r.is_kind(m, "FeatureMembership"))
                        .filter_map(|m| r.d_owned_member_element(m))
                        .take(1)
                        .collect()
                }
                None => Vec::new(),
            };
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if view_rendering_capability(effective.id) {
            let value = self.read_features(r, e, "Core-Types-Type-featureMembership")?;
            let memberships = local_handles(&value);
            self.charge(memberships.len().saturating_add(4))?;
            let rendering = memberships
                .into_iter()
                .find(|&m| r.element_type(m) == "ViewRenderingMembership")
                .and_then(|m| r.d_referenced_member(m, "RenderingUsage"));
            if let Some(Reference::Unresolved(spelling)) = rendering {
                return Err(PropertyError::UnresolvedReference(spelling));
            }
            let refs: Vec<Reference> = rendering.into_iter().collect();
            validate_mixed_references(r, effective, &refs)?;
            validate_mixed_references(r, requested, &refs)?;
            return Ok(shaped(refs, requested));
        }
        if viewpoint_stakeholder_capability(effective.id) {
            // The framed concerns as the receiver's own kind declares them,
            // so a viewpoint whose framed concerns are refused has no
            // answer here either.
            let concerns = match self
                .read(r, e, "framedConcern")
                .unwrap_or(Err(PropertyError::Approximate))?
            {
                DerivedValue::Elements(concerns) => concerns,
                DerivedValue::References(refs) => {
                    let mut concerns = Vec::with_capacity(refs.len());
                    for reference in refs {
                        match reference {
                            Reference::Element(concern) => concerns.push(concern),
                            _ => return Err(PropertyError::Approximate),
                        }
                    }
                    concerns
                }
                _ => return Err(PropertyError::Approximate),
            };
            // An ordered set: each stakeholder once, in the order of the
            // concerns and of each concern's feature memberships.
            let mut refs: Vec<ElementRef> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for concern in concerns {
                if !crate::json::type_features::supported_root(r.element_type(concern)) {
                    return Err(PropertyError::Approximate);
                }
                let value = self.read_features(r, concern, "Core-Types-Type-featureMembership")?;
                let memberships = local_handles(&value);
                self.charge(memberships.len())?;
                for stakeholder in memberships
                    .into_iter()
                    .filter(|&m| r.element_type(m) == "StakeholderMembership")
                    .filter_map(|m| r.d_owned_member_element(m))
                {
                    if seen.insert(stakeholder) {
                        refs.push(stakeholder);
                    }
                }
            }
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if association_type_capability(effective.id) {
            // `relatedType = associationEnd.type`: every end's complete
            // types in end order, an ordered, non-unique sequence. The
            // source type is its first, the target types the rest as an
            // ordered set.
            let value = self.read_features(r, e, "Core-Types-Type-endFeature")?;
            let mut related: Vec<ElementRef> = Vec::new();
            for end in local_handles(&value) {
                related.extend(self.type_projection(r, end)?);
            }
            self.charge(related.len())?;
            let refs: Vec<ElementRef> = match effective.name {
                "relatedType" => related,
                "sourceType" => related.into_iter().take(1).collect(),
                _ => {
                    let mut targets: Vec<ElementRef> = Vec::new();
                    for target in related.into_iter().skip(1) {
                        if !targets.contains(&target) {
                            targets.push(target);
                        }
                    }
                    targets
                }
            };
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        if effective.id == "Systems-Requirements-SatisfyRequirementUsage-satisfyingFeature" {
            let refs: Vec<_> = self.satisfying_feature(r, e)?.into_iter().collect();
            validate_mixed_references(r, effective, &refs)?;
            validate_mixed_references(r, requested, &refs)?;
            return Ok(shaped(refs, requested));
        }
        if effective.id.starts_with("Core-Types-Type-") {
            let value = self.read_features(r, e, effective.id)?;
            if let DerivedValue::References(refs) = &value {
                let handles: Vec<_> = refs
                    .iter()
                    .map(|reference| match reference {
                        Reference::Element(e) => *e,
                        _ => unreachable!("certified local handles"),
                    })
                    .collect();
                validate_references(r, effective, &handles)?;
                validate_references(r, requested, &handles)?;
            }
            return Ok(value);
        }
        if effective.id == "Systems-Occurrences-OccurrenceUsage-individualDefinition" {
            // `deriveOccurrenceUsageIndividualDefinition`: the first of the
            // occurrence definitions that is an OccurrenceDefinition with
            // `isIndividual`, if any. The occurrence definitions are read
            // as the receiver's own kind declares them, so a usage whose
            // occurrence definitions are refused has no answer here either.
            let base = self
                .read(r, e, "occurrenceDefinition")
                .unwrap_or(Err(PropertyError::Approximate))?;
            let DerivedValue::References(base) = base else {
                return Err(PropertyError::Approximate);
            };
            self.charge(base.len().saturating_add(1))?;
            let refs: Vec<ElementRef> = base
                .iter()
                .filter_map(Reference::element)
                .filter(|definition| {
                    r.is_kind(*definition, "OccurrenceDefinition")
                        && r.b.elements[definition.0]
                            .props
                            .get("isIndividual")
                            .and_then(|atom| atom.as_bool())
                            == Some(true)
                })
                .take(1)
                .collect();
            validate_references(r, effective, &refs)?;
            validate_references(r, requested, &refs)?;
            return Ok(shaped(
                refs.into_iter().map(Reference::Element).collect(),
                requested,
            ));
        }
        self.ensure_type_report(r, e)?;
        let report = self.cached.get(&e.0).expect("established current report");
        let refs: Result<&[ElementRef], FeatureTypeIssue> = match effective.id {
            "Core-Features-Feature-type"
            | "Systems-DefinitionAndUsage-Usage-definition"
            | "Systems-Attributes-AttributeUsage-attributeDefinition"
            | "Systems-Occurrences-OccurrenceUsage-occurrenceDefinition"
            | "Systems-Items-ItemUsage-itemDefinition"
            | "Systems-Parts-PartUsage-partDefinition"
            | "Systems-Ports-PortUsage-portDefinition"
            | "Systems-Connections-ConnectionUsage-connectionDefinition"
            | "Systems-Interfaces-InterfaceUsage-interfaceDefinition"
            | "Systems-Requirements-RequirementUsage-requirementDefinition"
            | "Systems-Requirements-ConcernUsage-concernDefinition"
            | "Systems-Views-RenderingUsage-renderingDefinition"
            | "Systems-Views-ViewUsage-viewDefinition"
            | "Systems-Allocations-AllocationUsage-allocationDefinition"
            | "Systems-Metadata-MetadataUsage-metadataDefinition"
            | "Kernel-Metadata-MetadataFeature-metaclass"
            | "Systems-Actions-ActionUsage-actionDefinition"
            | "Systems-States-StateUsage-stateDefinition"
            | "Systems-Calculations-CalculationUsage-calculationDefinition"
            | "Systems-Cases-CaseUsage-caseDefinition"
            | "Systems-AnalysisCases-AnalysisCaseUsage-analysisCaseDefinition"
            | "Systems-VerificationCases-VerificationCaseUsage-verificationCaseDefinition"
            | "Systems-UseCases-UseCaseUsage-useCaseDefinition"
            | "Systems-Flows-FlowUsage-flowDefinition"
            | "Kernel-Interactions-Flow-interaction"
            | "Systems-Enumerations-EnumerationUsage-enumerationDefinition"
            | "Systems-Constraints-ConstraintUsage-constraintDefinition"
            | "Systems-Views-ViewpointUsage-viewpointDefinition" => {
                report.types.as_ref().map(Vec::as_slice).map_err(|e| *e)
            }
            "Kernel-Behaviors-Step-behavior" => {
                report.behavior.as_ref().map(Vec::as_slice).map_err(|e| *e)
            }
            "Kernel-Functions-Expression-function" => report
                .function
                .as_ref()
                .map(|v| v.as_slice())
                .map_err(|e| *e),
            _ => unreachable!("audited capability identity"),
        };
        let refs: Vec<ElementRef> = refs
            .map_err(PropertyError::IncompleteTypeProjection)?
            .to_vec();

        // Report output, effective/requested validation and JSON reference
        // conversion all have bounded passes over fixed-length UUID identities.
        // Charge before cloning or serializing even when the report is cached.
        let amount = refs.len().saturating_mul(12).saturating_add(1);
        let used = self.steps.saturating_add(amount);
        if used > crate::eval::MAX_STEPS {
            self.steps = used;
            return Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::WorkLimit,
            ));
        }
        self.steps = used;
        // Item, Part and Requirement definitions subset the complete type
        // collection; the other Usage declarations (a port's, a connection's
        // and an interface's among them) redefine it and must validate
        // every type. A declaration that redefines one of the subsets has
        // that subset's value, every one of which must be of its own kind:
        // a concern's definition is its requirement definition, a view's
        // or a rendering's its part definition, a metadata usage's its
        // item definition.
        let subset_kind = match effective.id {
            "Systems-Items-ItemUsage-itemDefinition"
            | "Systems-Metadata-MetadataUsage-metadataDefinition" => Some("Structure"),
            "Systems-Parts-PartUsage-partDefinition"
            | "Systems-Views-RenderingUsage-renderingDefinition"
            | "Systems-Views-ViewUsage-viewDefinition" => Some("PartDefinition"),
            "Systems-Requirements-RequirementUsage-requirementDefinition"
            | "Systems-Requirements-ConcernUsage-concernDefinition" => {
                Some("RequirementDefinition")
            }
            // `deriveMetadataFeatureMetaclass`: the types that are
            // metaclasses, of which the first is taken below.
            "Kernel-Metadata-MetadataFeature-metaclass" => Some("Metaclass"),
            // A verification case's definitions subset its case
            // definitions; every other definition of a behavioral usage
            // redefines the complete collection and validates every type.
            "Systems-VerificationCases-VerificationCaseUsage-verificationCaseDefinition" => {
                Some("VerificationCaseDefinition")
            }
            _ => None,
        };
        if effective.id
            == "Systems-VerificationCases-VerificationCaseUsage-verificationCaseDefinition"
        {
            // What it subsets holds at most one case definition and
            // redefines the complete collection: where that is refused
            // (several types, or one that is no case definition) no subset
            // of it is certified either.
            if refs.len() > 1 {
                return Err(PropertyError::InvalidValue(
                    "multiple values for a single-valued redefinition".into(),
                ));
            }
            if refs
                .iter()
                .any(|e| !crate::metaclass::conforms(r.element_type(*e), "CaseDefinition"))
            {
                return Err(PropertyError::InvalidValue(
                    "expected CaseDefinition".into(),
                ));
            }
        }
        let mut refs: Vec<_> = refs
            .iter()
            .copied()
            .filter(|e| {
                subset_kind.is_none_or(|kind| crate::metaclass::conforms(r.element_type(*e), kind))
            })
            .collect();
        if effective.id == "Kernel-Metadata-MetadataFeature-metaclass" {
            // The first metaclass among the types, if any.
            refs.truncate(1);
        }
        if (effective.upper == Some(1) || requested.upper == Some(1)) && refs.len() > 1 {
            return Err(PropertyError::InvalidValue(
                "multiple values for a single-valued redefinition".into(),
            ));
        }
        validate_references(r, effective, &refs)?;
        validate_references(r, requested, &refs)?;
        Ok(shaped(
            refs.into_iter().map(Reference::Element).collect(),
            requested,
        ))
    }
    /// Make the receiver's complete type report, kept on the row once made
    /// (`cached`), unless the row cannot make one now.
    fn ensure_type_report(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<(), PropertyError> {
        self.charge(1)?;
        if r.b.positional_planning {
            return Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::UnsupportedProjection,
            ));
        }
        self.keep_current(r);
        if !self.cached.contains_key(&e.0) {
            let report = r.feature_type_report_with_budget(e, self.steps);
            self.steps = report.steps;
            self.charge(0)?;
            self.stamp_now(r);
            if self.cached.len() >= KEPT_RECEIVERS {
                self.cached.clear();
            }
            self.cached.insert(e.0, report);
            note_certificate();
        }
        Ok(())
    }
    /// The complete `Feature::type` of `e`, from its kept type report.
    fn type_projection(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Vec<ElementRef>, PropertyError> {
        self.ensure_type_report(r, e)?;
        let types = self
            .cached
            .get(&e.0)
            .expect("established current report")
            .types
            .as_ref()
            .map_err(|issue| PropertyError::IncompleteTypeProjection(*issue))?
            .clone();
        self.charge(types.len().saturating_mul(12).saturating_add(1))?;
        Ok(types)
    }
    /// The relationships `owner` owns in the published model, each checked
    /// to be carried by `owner`: the rows the structural reads below walk.
    fn checked_owned_relationships(
        &mut self,
        r: &mut ResolvedModel,
        owner: ElementRef,
    ) -> Result<Vec<ElementRef>, PropertyError> {
        use crate::json::{publication, semantic_ownership, structural_index::StoredStructure};
        if r.b.ensure_semantic_graph() != publication::Status::Ready {
            return Err(PropertyError::Approximate);
        }
        r.sync_semantic_publication();
        let raw = StoredStructure::for_query(&mut r.b, &mut self.steps)
            .ok_or(PropertyError::Approximate)?;
        if !raw.ids_unique {
            return Err(PropertyError::InvalidValue(
                "duplicate element identity".into(),
            ));
        }
        let rows = semantic_ownership::owned_relationships(&r.b, owner.0)
            .ok_or(PropertyError::Approximate)?;
        self.steps = self.steps.saturating_add(rows.len().saturating_mul(12));
        if self.steps > crate::eval::MAX_STEPS {
            return Err(PropertyError::Approximate);
        }
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(rows.len());
        for relationship in rows.iter() {
            if !seen.insert(relationship)
                || semantic_ownership::checked_relationship_carrier(
                    &r.b,
                    &raw,
                    relationship,
                    &mut self.steps,
                ) != Some(Some(owner.0))
            {
                return Err(PropertyError::InvalidValue(
                    "inconsistent owned relationship carrier".into(),
                ));
            }
            out.push(ElementRef(relationship));
        }
        Ok(out)
    }
    /// One of the lists KerML derives from `owner`'s owned relationships,
    /// read over the rows [`Self::checked_owned_relationships`] certifies,
    /// in their order.
    pub(super) fn owned_list(
        &mut self,
        r: &mut ResolvedModel,
        owner: ElementRef,
        list: OwnedList,
    ) -> Result<DerivedValue, PropertyError> {
        let rows = self.checked_owned_relationships(r, owner)?;
        let selected: Vec<ElementRef> = rows
            .into_iter()
            .filter(|&row| r.is_kind(row, list.row_kind()))
            .collect();
        if matches!(list, OwnedList::Memberships | OwnedList::FeatureMemberships) {
            return Ok(DerivedValue::Elements(selected));
        }
        // The elements the selected relationships own, each checked to be
        // owned through the relationship it is listed under.
        let mut owned = Vec::new();
        for relationship in selected {
            let children = r.b.elements[relationship.0].children.clone();
            self.steps = self.steps.saturating_add(children.len().saturating_add(1));
            if self.steps > crate::eval::MAX_STEPS {
                return Err(PropertyError::Approximate);
            }
            for &child in children.iter() {
                if r.b
                    .elements
                    .get(child)
                    .and_then(|row| row.owning_relationship)
                    != Some(relationship.0)
                {
                    return Err(PropertyError::InvalidValue(
                        "inconsistent owned related element".into(),
                    ));
                }
                owned.push(ElementRef(child));
            }
        }
        Ok(DerivedValue::Elements(owned))
    }
    /// `Connector::relatedFeature` by end position: the feature each
    /// certified end references through its owned ReferenceSubsetting, or
    /// `None` at an end that owns none. The positions are kept, as the
    /// compatibility read keeps them: the source end is the first end and
    /// the target ends the later ones whatever each references, so an end
    /// declared without a reference leaves its position empty rather than
    /// promoting the next end's feature (KerML's `deriveConnectorRelatedFeature`
    /// selects the non-null subsettings, a compaction that would lose the
    /// end order the source and target names mean). An end that references
    /// several things, a reference the model cannot read and a reference
    /// that never resolved hold their position as an error, so
    /// `sourceFeature` and `targetFeature` refuse only the positions they
    /// read; a target outside the model is reported as it is.
    #[allow(clippy::type_complexity)]
    fn related_features(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Vec<Option<Result<Reference, PropertyError>>>, PropertyError> {
        use FeatureStructureIssue as Issue;
        let structure = PropertyError::IncompleteFeatureStructure;
        let value = self.read_features(r, e, "Kernel-Connectors-Connector-connectorEnd")?;
        let ends = local_handles(&value);
        r.ensure_by_id();
        let mut related = Vec::with_capacity(ends.len());
        for (position, end) in ends.into_iter().enumerate() {
            let rows = self.checked_owned_relationships(r, end)?;
            self.charge(1)?;
            let mut subsettings = rows
                .into_iter()
                .filter(|&rel| r.element_type(rel) == "ReferenceSubsetting");
            let Some(rel) = subsettings.next() else {
                related.push(None);
                continue;
            };
            if subsettings.next().is_some() {
                related.push(Some(Err(structure(Issue::AmbiguousEndReference {
                    position,
                }))));
                continue;
            }
            let reference = r.b.elements[rel.0]
                .props
                .get("referencedFeature")
                .and_then(|atom| r.reference_of(atom));
            related.push(Some(match reference {
                None => Err(structure(Issue::InvalidRelationship)),
                Some(Reference::Unresolved(spelling)) => {
                    Err(PropertyError::UnresolvedReference(spelling))
                }
                Some(reference) => Ok(reference),
            }));
        }
        Ok(related)
    }
    /// `InstantiationExpression::argument` on a constructor expression of
    /// the default graph format, where the constructor owns its argument
    /// parameters directly (the canonical format hangs them under the
    /// authored result and reads them through the constructor binding
    /// report): KerML derives the arguments as the owned parameters'
    /// feature values (`ownedFeature.valuation.value`), so each
    /// ParameterMembership among the certified owned relationships must own
    /// an `in` parameter owning one FeatureValue that is neither a default
    /// nor an initial value, whose value is the argument. Any other shape
    /// refuses as an unsupported constructor configuration, a membership
    /// or value without a member as an invalid relationship.
    fn constructor_arguments(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Vec<ElementRef>, PropertyError> {
        use crate::json::ConstructorBindingIssue as Issue;
        let incomplete = PropertyError::IncompleteConstructorBindings;
        let rows = self.checked_owned_relationships(r, e)?;
        self.charge(rows.len())?;
        let memberships: Vec<ElementRef> = rows
            .into_iter()
            .filter(|&m| r.element_type(m) == "ParameterMembership")
            .collect();
        let mut arguments = Vec::new();
        for membership in memberships {
            let parameter = r
                .d_owned_member_element(membership)
                .ok_or(incomplete(Issue::InvalidRelationship))?;
            let inward = r.b.elements[parameter.0]
                .props
                .get("direction")
                .and_then(|atom| atom.as_str())
                == Some("in");
            if !inward {
                return Err(incomplete(Issue::UnsupportedConfiguration));
            }
            let parameter_rows = self.checked_owned_relationships(r, parameter)?;
            self.charge(parameter_rows.len().saturating_add(1))?;
            let mut values = parameter_rows
                .into_iter()
                .filter(|&rel| r.element_type(rel) == "FeatureValue");
            let (Some(value), None) = (values.next(), values.next()) else {
                return Err(incomplete(Issue::UnsupportedConfiguration));
            };
            let flagged = ["isDefault", "isInitial"].iter().any(|name| {
                r.b.elements[value.0]
                    .props
                    .get(name)
                    .and_then(|atom| atom.as_bool())
                    .unwrap_or(false)
            });
            if flagged {
                return Err(incomplete(Issue::UnsupportedConfiguration));
            }
            arguments.push(
                r.d_owned_member_element(value)
                    .ok_or(incomplete(Issue::InvalidRelationship))?,
            );
        }
        Ok(arguments)
    }
    /// `Flow::payloadFeature`: the first PayloadFeature among the owned
    /// features, read over the checked owned feature memberships.
    fn payload_feature(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Option<ElementRef>, PropertyError> {
        let rows = self.checked_owned_relationships(r, e)?;
        self.charge(rows.len())?;
        Ok(rows
            .into_iter()
            .filter(|&m| r.is_kind(m, "FeatureMembership"))
            .filter_map(|m| r.d_owned_member_element(m))
            .find(|&f| r.element_type(f) == "PayloadFeature"))
    }
    /// The subject parameter of a requirement or case (definition or
    /// usage): the owned member of the first SubjectMembership among its
    /// certified feature memberships, the inherited ones included.
    fn subject_parameter(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Option<ElementRef>, PropertyError> {
        let value = self.read_features(r, e, "Core-Types-Type-featureMembership")?;
        let memberships = local_handles(&value);
        self.charge(memberships.len())?;
        Ok(memberships
            .into_iter()
            .find(|&m| r.element_type(m) == "SubjectMembership")
            .and_then(|m| r.d_owned_member_element(m)))
    }
    /// `SatisfyRequirementUsage::satisfyingFeature`: the feature the subject
    /// parameter is bound to — in this lowering the subject's FeatureValue
    /// is a FeatureReferenceExpression whose referent's feature target it
    /// is. A subject without a value, a value of another kind and a
    /// reference without a referent are refused with that reason.
    fn satisfying_feature(
        &mut self,
        r: &mut ResolvedModel,
        e: ElementRef,
    ) -> Result<Option<Reference>, PropertyError> {
        use FeatureStructureIssue as Issue;
        let structure = PropertyError::IncompleteFeatureStructure;
        let Some(subject) = self.subject_parameter(r, e)? else {
            return Ok(None);
        };
        let rows = self.checked_owned_relationships(r, subject)?;
        self.charge(rows.len().saturating_add(4))?;
        let value = rows
            .into_iter()
            .find(|&rel| r.element_type(rel) == "FeatureValue")
            .and_then(|fv| r.d_owned_member_element(fv))
            .ok_or(structure(Issue::SubjectWithoutValue))?;
        if r.element_type(value) != "FeatureReferenceExpression" {
            return Err(structure(Issue::ValueNotFeatureReference));
        }
        let referent = r
            .d_referent(value)
            .ok_or(structure(Issue::ReferentMissing))?;
        let target = match referent {
            Reference::Element(f) => r.d_feature_target(f),
            outside => outside,
        };
        if let Reference::Unresolved(spelling) = target {
            return Err(PropertyError::UnresolvedReference(spelling));
        }
        Ok(Some(target))
    }
}

/// The local handles a certified sequence value carries.
fn local_handles(value: &DerivedValue) -> Vec<ElementRef> {
    let DerivedValue::References(refs) = value else {
        unreachable!("certified Type sequences are reference lists")
    };
    refs.iter()
        .map(|reference| match reference {
            Reference::Element(e) => *e,
            _ => unreachable!("certified local handles"),
        })
        .collect()
}

/// The shape the requested declaration gives a reference value: one
/// reference (or null) for a single-valued declaration, the list otherwise.
fn shaped(refs: Vec<Reference>, requested: &semantic_catalog::PropertySpec) -> DerivedValue {
    if requested.upper == Some(1) {
        refs.into_iter()
            .next()
            .map(DerivedValue::Reference)
            .unwrap_or(DerivedValue::Null)
    } else {
        DerivedValue::References(refs)
    }
}

/// [`validate_references`] over references that may leave the model: the
/// cardinality holds over all of them, and the kind and uniqueness checks
/// over the local handles (an element outside the model cannot be
/// classified here and is reported as it is).
fn validate_mixed_references(
    r: &ResolvedModel,
    spec: &semantic_catalog::PropertySpec,
    refs: &[Reference],
) -> Result<(), PropertyError> {
    if refs.len() < spec.lower {
        return Err(PropertyError::MissingRequiredValue);
    }
    if spec.upper.is_some_and(|upper| refs.len() > upper) {
        return Err(PropertyError::InvalidValue(
            "multiple values for a single-valued redefinition".into(),
        ));
    }
    let local: Vec<ElementRef> = refs.iter().filter_map(Reference::element).collect();
    let relaxed = semantic_catalog::PropertySpec {
        lower: 0,
        upper: None,
        ..*spec
    };
    validate_references(r, &relaxed, &local)
}
/// Certified local handles avoid the independent ResolvedModel by_id map.
/// This enforces the same reference cardinality, uniqueness and target-kind
/// constraints as JSON property validation without a cold whole-model rebuild.
fn validate_references(
    r: &ResolvedModel,
    spec: &semantic_catalog::PropertySpec,
    refs: &[ElementRef],
) -> Result<(), PropertyError> {
    if refs.len() < spec.lower {
        return Err(PropertyError::MissingRequiredValue);
    }
    if spec.upper.is_some_and(|upper| refs.len() > upper) {
        return Err(PropertyError::InvalidValue(
            "multiple values for a single-valued redefinition".into(),
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for target in refs {
        let element =
            r.b.elements
                .get(target.0)
                .ok_or_else(|| PropertyError::InvalidValue("missing certified reference".into()))?;
        if spec.unique && !seen.insert(element.id) {
            return Err(PropertyError::InvalidValue(
                "duplicate value in a unique property".into(),
            ));
        }
        if !crate::metaclass::conforms(element.ty, spec.target) {
            return Err(PropertyError::InvalidValue(format!(
                "expected {}",
                spec.target
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        json::{Derived, Derives, derives},
        model::Model,
    };
    const LIB: &str = "standard library package Base {classifier Anything; feature things:Anything;} standard library package Occurrences {class Occurrence specializes Base::Anything; feature occurrences:Occurrence subsets Base::things;} standard library package Performances {behavior Performance specializes Occurrences::Occurrence; function Evaluation specializes Performance; step performances:Performance subsets Occurrences::occurrences; expr evaluations:Evaluation subsets performances;}";
    fn fixture(source: &str) -> ResolvedModel {
        let mut m = Model::new();
        assert!(
            m.add_library_source("certified-lib.kerml", LIB)
                .diagnostics
                .is_empty()
        );
        assert!(
            m.add_source("certified-user.kerml", source)
                .diagnostics
                .is_empty()
        );
        ResolvedModel::build(&m)
    }
    fn full(r: &mut ResolvedModel) {
        r.set_closure_policy(ClosurePolicy::Closure {
            include_implied: true,
        });
    }
    #[test]
    fn result_and_argument_output_budget_errors_keep_their_report_family() {
        let mut r = fixture("function F {in a; return r;} feature call=F(a=1);");
        full(&mut r);
        let f = r.resolve_qualified("F").unwrap();
        let call = ElementRef(
            r.b.elements
                .iter()
                .position(|e| e.ty == "InvocationExpression")
                .unwrap(),
        );
        assert!(r.function_result_report(f).result.is_ok());
        let used = r.function_result_report(f).steps;
        assert!(
            r.function_result_report_with_budget(f, crate::eval::MAX_STEPS - used - 6)
                .result
                .is_ok()
        );
        let mut row = CheckedRow {
            steps: crate::eval::MAX_STEPS - used - 6,
            ..Default::default()
        };
        assert_eq!(
            row.read(&mut r, f, "result"),
            Some(Err(PropertyError::IncompleteFunctionResult(
                crate::json::TypeInputIssue::WorkLimit
            )))
        );
        assert!(r.invocation_binding_report(call).arguments.is_ok());
        let used = r.invocation_binding_report(call).steps;
        assert!(
            r.invocation_binding_report_with_budget(call, crate::eval::MAX_STEPS - used - 6)
                .arguments
                .is_ok()
        );
        let mut row = CheckedRow {
            steps: crate::eval::MAX_STEPS - used - 6,
            ..Default::default()
        };
        assert_eq!(
            row.read(&mut r, call, "argument"),
            Some(Err(PropertyError::IncompleteInvocationBindings(
                crate::json::InvocationBindingIssue::WorkLimit
            )))
        );
        assert!(r.property(f, "result").is_ok());
        assert!(r.property(call, "argument").is_ok());
    }
    /// The public reads share one kept row: a receiver's certificate answers
    /// its later reads of the same or another type-dependent property, a
    /// stale stamp drops every certificate before the next is made, and the
    /// work allowance starts over with each public read.
    #[test]
    fn public_reads_keep_a_receivers_certificate_between_calls() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; \
             expr f : F subsets Performances::evaluations; \
             expr g : F subsets Performances::evaluations;",
        );
        full(&mut r);
        let f = r.resolve_qualified("f").unwrap();
        let g = r.resolve_qualified("g").unwrap();
        let before = certificates_made();
        let first = r.property(f, "type").unwrap();
        assert_eq!(certificates_made(), before + 1);
        assert_eq!(r.property(f, "type").unwrap(), first);
        assert_eq!(
            certificates_made(),
            before + 1,
            "the kept certificate answered"
        );
        assert!(r.property(g, "type").is_ok());
        assert_eq!(certificates_made(), before + 2);
        assert_eq!(r.checked_row.cached.len(), 2);
        assert_eq!(r.property(f, "type").unwrap(), first);
        assert_eq!(certificates_made(), before + 2, "both receivers are kept");
        // A stale stamp drops every certificate; the read makes its own again.
        r.checked_row.stamp.as_mut().unwrap().len += 1;
        assert_eq!(r.property(f, "type").unwrap(), first);
        assert_eq!(certificates_made(), before + 3);
        assert_eq!(r.checked_row.cached.len(), 1);
        // The allowance is per public read, not per row.
        r.checked_row.steps = crate::eval::MAX_STEPS;
        assert_eq!(r.property(f, "type").unwrap(), first);
        assert!(r.checked_row.steps < crate::eval::MAX_STEPS);
        // The derived-exact read shares the row.
        assert_eq!(certificates_made(), before + 3);
        assert!(r.derived_exact(f, "type").is_ok());
        assert_eq!(certificates_made(), before + 3);
    }
    /// A usage's variability verdict is kept too: `mayTimeVary` and
    /// `isVariable` read one verdict, and a second read of either costs a
    /// step, not a certification.
    #[test]
    fn public_reads_keep_a_usages_variability_verdict() {
        let mut model = Model::new();
        model.add_source("usage.sysml", "ref x; ref y;");
        let mut r = ResolvedModel::build(&model);
        full(&mut r);
        let x = r.resolve_qualified("x").unwrap();
        let y = r.resolve_qualified("y").unwrap();
        let before = certificates_made();
        assert_eq!(r.property(x, "mayTimeVary"), Ok(serde_json::json!(false)));
        assert_eq!(certificates_made(), before + 1);
        assert_eq!(r.property(x, "isVariable"), Ok(serde_json::json!(false)));
        assert_eq!(r.property(x, "mayTimeVary"), Ok(serde_json::json!(false)));
        assert_eq!(
            certificates_made(),
            before + 1,
            "one verdict serves both reads"
        );
        assert_eq!(r.property(y, "isVariable"), Ok(serde_json::json!(false)));
        assert_eq!(certificates_made(), before + 2);
        assert_eq!(r.checked_row.variability.len(), 2);
        r.checked_row.stamp.as_mut().unwrap().len += 1;
        assert_eq!(r.property(x, "isVariable"), Ok(serde_json::json!(false)));
        assert_eq!(
            certificates_made(),
            before + 3,
            "a stale verdict is made again"
        );
        assert_eq!(r.checked_row.variability.len(), 1);
    }
    #[test]
    fn input_checked_row_budget_is_cumulative_and_retryable() {
        let mut r = fixture("function F { in a; }");
        full(&mut r);
        let f = r.resolve_qualified("F").unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read(&mut r, f, "input").unwrap().is_ok());
        let used = row.steps;
        assert!(row.read(&mut r, f, "input").unwrap().is_ok());
        assert!(row.steps > used);
        row.steps = crate::eval::MAX_STEPS;
        assert_eq!(
            row.read(&mut r, f, "input"),
            Some(Err(PropertyError::IncompleteTypeInput(
                crate::json::TypeInputIssue::WorkLimit
            )))
        );
        assert!(r.property(f, "input").is_ok());
    }
    #[test]
    fn usage_aliases_share_checked_row_work_without_legacy_type_errors() {
        let mut model = Model::new();
        model.add_source("usage.sysml", "ref x;");
        let mut r = ResolvedModel::build(&model);
        full(&mut r);
        let x = r.resolve_qualified("x").unwrap();
        let mut row = CheckedRow::default();
        assert_eq!(
            row.read(&mut r, x, "mayTimeVary"),
            Some(Ok(DerivedValue::Bool(false)))
        );
        let used = row.steps;
        assert_eq!(
            row.read(&mut r, x, "isVariable"),
            Some(Ok(DerivedValue::Bool(false)))
        );
        assert!(row.steps > used);
        row.steps = crate::eval::MAX_STEPS;
        assert_eq!(
            row.read(&mut r, x, "isVariable"),
            Some(Err(PropertyError::IncompleteUsageVariability(
                crate::json::UsageVariabilityIssue::WorkLimit
            )))
        );
        assert_eq!(r.property(x, "mayTimeVary"), Ok(serde_json::json!(false)));
    }

    #[test]
    fn warm_checked_row_refuses_an_in_progress_positional_sentinel() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; expr e:F subsets Performances::evaluations;",
        );
        full(&mut r);
        let e = r.resolve_qualified("e").unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read(&mut r, e, "function").unwrap().is_ok());
        let plan = r.b.positional_redefinitions.replace(Default::default());
        r.b.positional_planning = true;
        assert!(!row.stamp.as_ref().unwrap().current(&r));
        assert_eq!(
            row.read(&mut r, e, "function").unwrap(),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::UnsupportedProjection
            ))
        );
        r.b.positional_planning = false;
        r.b.positional_redefinitions = plan;
        assert!(row.read(&mut r, e, "function").unwrap().is_ok());
    }

    #[test]
    fn checked_reads_certify_full_policy_and_preserve_compatibility_with_qualified_fidelity() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; expr e:F subsets Performances::evaluations;",
        );
        let e = r.resolve_qualified("e").unwrap();
        let f = r.resolve_qualified("F").unwrap();
        let baseline = r.derived(e, "type");
        let rows = r.elements().count();
        let ids: Vec<_> = r.user_elements().map(|e| r.element_id(e)).collect();
        assert_eq!(derives("Expression", "type"), Derives::Passthrough);
        for policy in [
            ClosurePolicy::Passthrough,
            ClosurePolicy::Closure {
                include_implied: false,
            },
        ] {
            r.set_closure_policy(policy);
            assert_eq!(r.property(e, "type"), Err(PropertyError::Approximate));
            assert_eq!(
                r.derived_exact(e, "function"),
                Err(PropertyError::Approximate)
            );
            assert_eq!(r.closure_policy(), policy);
        }
        full(&mut r);
        let reference = serde_json::json!({"@id":r.element_id(f).to_string()});
        assert_eq!(
            r.property(e, "type"),
            Ok(serde_json::json!([reference.clone()]))
        );
        assert_eq!(r.property(e, "function"), Ok(reference.clone()));
        assert_eq!(
            r.property(e, "behavior"),
            Ok(serde_json::json!([reference]))
        );
        assert_eq!(
            r.derived_exact(e, "function"),
            Ok(DerivedValue::Reference(Reference::Element(f)))
        );
        assert_eq!(
            r.derived_exact(e, "behavior"),
            Ok(DerivedValue::References(vec![Reference::Element(f)]))
        );
        assert_eq!(r.derived(e, "type"), baseline);
        assert_eq!(r.elements().count(), rows);
        assert_eq!(
            r.user_elements()
                .map(|e| r.element_id(e))
                .collect::<Vec<_>>(),
            ids
        );
        assert!(
            conditional_property_capability("Kernel-Functions-Expression-function")
                .unwrap()
                .requires_full_closure
        );
        assert!(conditional_property_capability("function").is_none());
        assert!(matches!(r.derived(e, "function"), Derived::Value(_)));
    }
    #[test]
    fn effective_function_multiplicity_governs_behavior_alias_but_not_complete_feature_type() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; function G specializes Performances::Evaluation; expr e:F,G subsets Performances::evaluations;",
        );
        full(&mut r);
        let e = r.resolve_qualified("e").unwrap();
        assert!(r.property(e, "type").is_ok());
        assert_eq!(
            r.property(e, "function"),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::InvalidFunctionMultiplicity
            ))
        );
        assert_eq!(
            r.derived_exact(e, "function"),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::InvalidFunctionMultiplicity
            ))
        );
        for name in ["function", "behavior"] {
            assert_eq!(
                r.property(e, name),
                Err(PropertyError::IncompleteTypeProjection(
                    FeatureTypeIssue::InvalidFunctionMultiplicity
                ))
            );
            assert_eq!(
                r.derived_exact(e, name),
                Err(PropertyError::IncompleteTypeProjection(
                    FeatureTypeIssue::InvalidFunctionMultiplicity
                ))
            );
        }
    }
    #[test]
    fn checked_export_reports_missing_evidence_without_changing_compatibility() {
        // Generic Expression/Step ancestry supplies both Feature roles even
        // when the source and the canonical evaluations omit their subsetting.
        let mut intact = Model::new();
        let library = LIB.replace(
            "expr evaluations:Evaluation subsets performances;",
            "expr evaluations:Evaluation;",
        );
        assert_ne!(library, LIB);
        assert!(
            intact
                .add_library_source("intact.kerml", &library)
                .diagnostics
                .is_empty()
        );
        assert!(
            intact
                .add_source(
                    "complete.kerml",
                    "function F specializes Performances::Evaluation; expr complete:F;"
                )
                .diagnostics
                .is_empty()
        );
        let mut positive = ResolvedModel::build(&intact);
        full(&mut positive);
        let evaluations = positive
            .resolve_qualified("Performances::evaluations")
            .unwrap()
            .0;
        let performances = positive
            .resolve_qualified("Performances::performances")
            .unwrap()
            .0;
        assert_eq!(
            crate::json::type_relations::TypeRelations::default().specializes(
                &mut positive.b,
                evaluations,
                performances,
                &mut 0
            ),
            crate::json::type_relations::RelationFact::Yes
        );
        let complete = positive.resolve_qualified("complete").unwrap();
        let complete_id = positive.element_id(complete);
        let positive_issues = positive.to_full_json_strict().unwrap_err().issues;
        assert!(!positive_issues.iter().any(|i| i.element_id == complete_id
            && matches!(i.property.as_str(), "type" | "function" | "behavior")));

        // Remove the canonical Step Feature entirely, including its authored
        // reference from evaluations. Only the required implied family is
        // missing; no invalid authored endpoint obscures that qualification.
        let library = LIB
            .replace(
                "step performances:Performance subsets Occurrences::occurrences;",
                "",
            )
            .replace(
                "expr evaluations:Evaluation subsets performances;",
                "expr evaluations:Evaluation;",
            );
        assert_ne!(library, LIB);
        let mut model = Model::new();
        assert!(
            model
                .add_library_source("broken-evaluation-base.kerml", &library)
                .diagnostics
                .is_empty()
        );
        assert!(model.add_source("missing-export.kerml",
            "function F specializes Performances::Evaluation; expr missing:F; feature call=F();"
        ).diagnostics.is_empty());
        let mut r = ResolvedModel::build(&model);
        full(&mut r);
        assert!(r.resolve_qualified("Performances::evaluations").is_some());
        assert!(r.resolve_qualified("Performances::performances").is_none());
        assert!(r.resolve_qualified("Performances::Performance").is_some());
        let missing = r.resolve_qualified("missing").unwrap();
        let before_type = r.property(missing, "type");
        let before_function = r.property(missing, "function");
        let before_export = r.to_full_json_strict();
        let compatibility_type = r.derived(missing, "type");
        assert_eq!(
            r.property(missing, "type"),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::MissingRequiredFamilies
            ))
        );
        let call = r.resolve_qualified("call").unwrap();
        let invocation = r.members_via(call, "FeatureValue")[0];
        assert!(matches!(
            r.property(invocation, "function"),
            Err(PropertyError::IncompleteTypeProjection(_))
        ));
        let missing_id = r.element_id(missing);
        let issues = r.to_full_json_strict().unwrap_err().issues;
        assert!(issues.iter().any(|i| i.element_id == missing_id
            && i.property == "type"
            && matches!(i.reason, PropertyError::IncompleteTypeProjection(_))));
        assert!(
            !issues.is_empty(),
            "other unsupported properties still refuse whole export"
        );
        assert_eq!(r.property(missing, "type"), before_type);
        assert_eq!(r.property(missing, "function"), before_function);
        assert_eq!(r.to_full_json_strict(), before_export);
        assert_eq!(r.derived(missing, "type"), compatibility_type);
    }
    #[test]
    fn ordered_type_row_shares_one_current_certificate_across_components() {
        let mut r = fixture("function F {in a; out b; return answer;}");
        full(&mut r);
        let f = r.resolve_qualified("F").unwrap();
        let a = r.resolve_qualified("F::a").unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read(&mut r, f, "feature").unwrap().is_ok());
        let first = row.steps;
        for name in [
            "featureMembership",
            "input",
            "output",
            "endFeature",
            "inheritedMembership",
            "inheritedFeature",
            "result",
        ] {
            assert!(row.read(&mut r, f, name).unwrap().is_ok(), "{name}");
        }
        // A behavior's directed features read as its parameters, which
        // redefine them: the same certificate, in the same order.
        let directed = row.read(&mut r, f, "directedFeature").unwrap().unwrap();
        assert_eq!(row.read(&mut r, f, "parameter").unwrap().unwrap(), directed);
        let DerivedValue::References(directed) = directed else {
            panic!("a list");
        };
        assert_eq!(directed.len(), 3, "a, b and the result");
        assert!(
            row.read_namespace(&mut r, f, "Root-Namespaces-Namespace-membership")
                .is_ok()
        );
        assert!(
            row.steps - first < 500,
            "one row must reuse its complete certificate"
        );
        r.b.set(a.0, "direction", serde_json::json!("out"));
        assert_eq!(
            row.read(&mut r, f, "input").unwrap(),
            Ok(DerivedValue::References(vec![]))
        );
        r.b.set(a.0, "direction", serde_json::json!(false));
        assert!(matches!(
            row.read(&mut r, f, "feature").unwrap(),
            Err(PropertyError::IncompleteTypeFeatures(_))
        ));
        r.b.set(a.0, "direction", serde_json::json!("in"));
        assert!(row.read(&mut r, f, "feature").unwrap().is_ok());
        row.steps = crate::eval::MAX_STEPS;
        assert_eq!(
            row.read(&mut r, f, "input").unwrap(),
            Err(PropertyError::IncompleteTypeInput(
                crate::json::TypeInputIssue::WorkLimit
            ))
        );
        assert!(
            CheckedRow::default()
                .read(&mut r, f, "feature")
                .unwrap()
                .is_ok()
        );
    }
    #[test]
    fn row_cache_reuses_one_proof_and_refuses_same_length_or_metadata_changes() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; expr e:F subsets Performances::evaluations;",
        );
        full(&mut r);
        let e = r.resolve_qualified("e").unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read(&mut r, e, "type").unwrap().is_ok());
        let first_steps = row.steps;
        assert!(row.read(&mut r, e, "function").unwrap().is_ok());
        assert!(row.steps - first_steps < 100, "same row reuses report");
        let relation = r.b.elements[e.0]
            .owned_relationships
            .iter()
            .copied()
            .find(|&i| r.b.elements[i].ty == "FeatureTyping")
            .unwrap();
        let original = r.b.elements[relation].props.clone();
        r.b.elements[relation].props.insert(
            "target",
            serde_json::json!([{"@id":uuid::Uuid::new_v4().to_string()}]),
        );
        assert!(matches!(
            row.read(&mut r, e, "type").unwrap(),
            Err(PropertyError::IncompleteTypeProjection(_))
        ));
        r.b.elements[relation].props = original;
        assert!(row.read(&mut r, e, "type").unwrap().is_ok());
        r.b.metadata_associations_incomplete = true;
        r.b.metadata_association_generation = Some(Arc::new(()));
        assert!(matches!(
            row.read(&mut r, e, "type").unwrap(),
            Err(PropertyError::IncompleteTypeProjection(_))
        ));
        r.b.metadata_associations_incomplete = false;
        r.b.metadata_association_generation = Some(Arc::new(()));
        assert!(row.read(&mut r, e, "type").unwrap().is_ok());
        row.steps = crate::eval::MAX_STEPS;
        assert_eq!(
            row.read(&mut r, e, "function").unwrap(),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::WorkLimit
            ))
        );
        assert!(
            CheckedRow::default()
                .read(&mut r, e, "function")
                .unwrap()
                .is_ok()
        );
    }
    #[test]
    fn cold_large_read_obeys_remaining_budget_without_initializing_legacy_uuid_map() {
        let mut source = String::from(
            "function F specializes Performances::Evaluation; expr e:F subsets Performances::evaluations;",
        );
        for i in 0..10_000 {
            source.push_str(&format!(" feature unrelated{i};"));
        }
        let mut r = fixture(&source);
        full(&mut r);
        let e = r.resolve_qualified("e").unwrap();
        r.by_id = std::sync::Arc::default();
        r.by_id_built_for = usize::MAX;
        let mut row = CheckedRow {
            steps: crate::eval::MAX_STEPS - 10,
            ..CheckedRow::default()
        };
        assert_eq!(
            row.read(&mut r, e, "function").unwrap(),
            Err(PropertyError::IncompleteTypeProjection(
                FeatureTypeIssue::WorkLimit
            ))
        );
        assert!(r.by_id.is_empty());
        assert_eq!(r.by_id_built_for, usize::MAX);
        assert!(r.property(e, "function").is_ok());
        assert!(r.by_id.is_empty());
        assert_eq!(r.by_id_built_for, usize::MAX);
    }
    #[test]
    fn same_length_uuid_remap_uses_certified_handles_even_with_stale_legacy_index() {
        let mut r = fixture(
            "function F specializes Performances::Evaluation; expr e:F subsets Performances::evaluations; package Spare;",
        );
        full(&mut r);
        let e = r.resolve_qualified("e").unwrap();
        let f = r.resolve_qualified("F").unwrap();
        let spare = r.resolve_qualified("Spare").unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read(&mut r, e, "function").unwrap().is_ok());
        r.ensure_by_id();
        let old_index = r.by_id.clone();
        let size = r.b.elements.len();
        let target_id = r.element_id(spare);
        r.override_ids(&std::collections::HashMap::from([
            (r.element_id(f), target_id),
            (target_id, uuid::Uuid::new_v4()),
        ]));
        assert_eq!(r.b.elements.len(), size);
        r.by_id = old_index;
        r.by_id_built_for = size;
        assert_eq!(r.by_id.get(&target_id), Some(&spare.0));
        assert_eq!(
            row.read(&mut r, e, "function").unwrap(),
            Ok(DerivedValue::Reference(Reference::Element(f)))
        );
        assert_eq!(
            r.property(e, "function"),
            Ok(serde_json::json!({"@id":target_id.to_string()}))
        );
        assert_eq!(
            r.by_id.get(&target_id),
            Some(&spare.0),
            "new path must not query or rebuild this separate stale map"
        );
    }
}

#[cfg(test)]
mod owned_source_tests {
    use super::*;
    use crate::model::Model;
    use serde_json::{Value, json};

    fn fixture(source: &str) -> ResolvedModel {
        let mut model = Model::new();
        assert!(
            model
                .add_source("source.kerml", source)
                .diagnostics
                .is_empty()
        );
        ResolvedModel::build(&model)
    }
    fn relation(r: &ResolvedModel) -> ElementRef {
        r.user_elements()
            .find(|&e| r.element_type(e) == "TypeFeaturing")
            .unwrap()
    }
    fn aliases(r: &mut ResolvedModel, e: ElementRef, source: Value) {
        assert_eq!(r.property(e, "featureOfType"), Ok(source.clone()));
        assert_eq!(r.property(e, "source"), Ok(json!([source])));
    }
    #[test]
    fn structural_relationship_reads_refuse_duplicate_owners_and_exhausted_work() {
        let mut r = fixture("class A; feature x : A;");
        let x = r.resolve_qualified("x").unwrap();
        let baseline = r.property(x, "ownedRelationship").unwrap();
        assert!(!baseline.as_array().unwrap().is_empty());
        let relationship = r.b.elements[x.0].owned_relationships[0];
        r.b.elements[x.0].owned_relationships.push(relationship);
        assert!(r.property(x, "ownedRelationship").is_err());

        let mut r = fixture("class A; feature x : A;");
        let x = r.resolve_qualified("x").unwrap();
        let mut row = CheckedRow {
            steps: crate::eval::MAX_STEPS,
            ..Default::default()
        };
        assert!(row.owned_relationships(&mut r, x).is_err());
    }
    #[test]
    fn sparse_and_standalone_source_aliases_are_exact_under_every_policy() {
        for source in [
            "class A; feature x featured by A;",
            "class A; feature x; featuring x by A;",
        ] {
            let mut r = fixture(source);
            let e = relation(&r);
            let x = r.resolve_qualified("x").unwrap();
            let expected = json!({"@id":r.element_id(x).to_string()});
            let old = r.element_properties(e);
            let ids: Vec<_> = r.user_elements().map(|e| r.element_id(e)).collect();
            for policy in [
                ClosurePolicy::Passthrough,
                ClosurePolicy::Closure {
                    include_implied: false,
                },
                ClosurePolicy::Closure {
                    include_implied: true,
                },
            ] {
                r.set_closure_policy(policy);
                aliases(&mut r, e, expected.clone());
                assert_eq!(r.element_properties(e), old);
                let id = r.element_id(e);
                if let Err(report) = r.to_full_json_strict() {
                    assert!(!report.issues.iter().any(|issue| issue.element_id == id
                        && matches!(issue.property.as_str(), "source" | "featureOfType")));
                }
            }
            assert_eq!(
                ids,
                r.user_elements()
                    .map(|e| r.element_id(e))
                    .collect::<Vec<_>>()
            );
        }
    }
    #[test]
    fn present_bad_aliases_and_invalid_carriers_never_fall_back() {
        for (key, value) in [
            ("featureOfType", Value::Null),
            ("featureOfType", json!(false)),
            ("source", json!([])),
            ("source", json!([{"@ref":"x"}])),
            (
                "source",
                json!({"@id":"00000000-0000-0000-0000-000000000001"}),
            ),
            ("relatedElement", json!([])),
            ("owningRelatedElement", Value::Null),
            ("owningFeatureOfType", Value::Null),
        ] {
            let mut r = fixture("class A; feature x featured by A;");
            let e = relation(&r);
            assert!(r.property(e, "source").is_ok());
            r.b.set(e.0, key, value);
            for name in ["source", "featureOfType"] {
                assert!(r.property(e, name).is_err(), "{key}/{name}");
            }
        }
        for kind in 0..5 {
            let mut r = fixture("class A; class B; feature x featured by A; feature y;");
            let e = relation(&r);
            let x = r.resolve_qualified("x").unwrap();
            let y = r.resolve_qualified("y").unwrap();
            let a = r.resolve_qualified("A").unwrap();
            match kind {
                0 => {
                    let id = r.element_id(y);
                    r.b.set(e.0, "featureOfType", json!({"@id":id.to_string()}));
                    r.b.set(e.0, "source", json!([{"@id":r.element_id(x).to_string()}]));
                }
                1 => {
                    let id = r.element_id(a);
                    r.b.set(e.0, "featureOfType", json!({"@id":id.to_string()}));
                }
                2 => {
                    r.b.elements[y.0].owned_relationships = vec![e.0].into();
                }
                3 => {
                    r.b.elements[y.0].id = r.element_id(x);
                }
                _ => {
                    r.b.elements[x.0].set_ty("Package");
                }
            }
            assert!(r.property(e, "featureOfType").is_err(), "case {kind}");
        }
    }
    #[test]
    fn generic_aliases_external_ids_and_same_length_mutation_are_revalidated() {
        let mut r = fixture("class A; class B; feature x; feature y; featuring x by A;");
        let e = relation(&r);
        let x = r.resolve_qualified("x").unwrap();
        let y = r.resolve_qualified("y").unwrap();
        let a = r.resolve_qualified("A").unwrap();
        let b = r.resolve_qualified("B").unwrap();
        let xid = json!({"@id":r.element_id(x).to_string()});
        let yid = json!({"@id":r.element_id(y).to_string()});
        aliases(&mut r, e, xid.clone());
        // Shape-preserving source edit must not reuse the previous answer.
        r.b.set(e.0, "featureOfType", yid.clone());
        aliases(&mut r, e, yid.clone());
        r.b.set(e.0, "source", json!([yid]));
        r.b.set(e.0, "target", json!([{"@id":r.element_id(a).to_string()}]));
        assert!(r.property(e, "source").is_ok());
        r.b.set(e.0, "target", json!([{"@id":r.element_id(b).to_string()}]));
        // Opposite target evidence does not define the source's identity.
        assert!(r.property(e, "source").is_ok());
        let mut props = r.b.elements[e.0].props.to_json();
        props.remove("featureOfType");
        props.remove("featuringType");
        let mut replacement = crate::properties::Properties::new();
        for (key, value) in props {
            replacement.insert(&key, value);
        }
        r.b.elements[e.0].props = replacement;
        // Both endpoints stored only under generic singleton-array aliases.
        let expected = json!({"@id":r.element_id(y).to_string()});
        aliases(&mut r, e, expected);
        let external = json!({"@id":"fe1c5e00-959e-4b3b-9512-b0ae7ed3799d"});
        r.b.set(e.0, "source", json!([external.clone()]));
        aliases(&mut r, e, external);
    }
    #[test]
    fn unrelated_target_absence_or_resolution_does_not_hide_known_source() {
        for value in [
            None,
            Some(json!({"@ref":"Missing"})),
            Some(Value::Null),
            Some(json!(false)),
        ] {
            let mut r = fixture("class A; feature x featured by A;");
            let e = relation(&r);
            let x = r.resolve_qualified("x").unwrap();
            let expected = json!({"@id":r.element_id(x).to_string()});
            let mut props = r.b.elements[e.0].props.to_json();
            props.remove("featuringType");
            let mut replacement = crate::properties::Properties::new();
            for (key, value) in props {
                replacement.insert(&key, value);
            }
            r.b.elements[e.0].props = replacement;
            if let Some(value) = value {
                r.b.set(e.0, "featuringType", value);
            }
            aliases(&mut r, e, expected);
        }
    }
    #[test]
    fn related_element_target_tail_does_not_define_source_identity() {
        for tail in [
            vec![],
            vec![json!({"@ref":"Missing"})],
            vec![Value::Null, json!(false)],
        ] {
            let mut r = fixture("class A; feature x featured by A;");
            let e = relation(&r);
            let x = r.resolve_qualified("x").unwrap();
            let source = json!({"@id":r.element_id(x).to_string()});
            let mut related = vec![source.clone()];
            related.extend(tail);
            r.b.set(e.0, "relatedElement", json!(related));
            aliases(&mut r, e, source);
        }
    }
    #[test]
    fn row_budget_accumulates_alias_reads_and_exhaustion_is_retryable() {
        let mut r = fixture("class A; feature x featured by A;");
        let e = relation(&r);
        let (_, spec) = semantic_catalog::property("TypeFeaturing", "featureOfType").unwrap();
        let spec = spec.unwrap();
        let mut row = CheckedRow::default();
        assert!(row.read_owned_source(&mut r, e, spec).unwrap().is_ok());
        let first = row.steps;
        assert!(row.read_owned_source(&mut r, e, spec).unwrap().is_ok());
        assert!(row.steps > first);
        row.steps = crate::eval::MAX_STEPS;
        assert_eq!(
            row.read_owned_source(&mut r, e, spec),
            Some(Err(PropertyError::NotComputed))
        );
        assert!(r.property(e, "source").is_ok());
        r.b.positional_planning = true;
        assert!(r.property(e, "source").is_err());
        r.b.positional_planning = false;
        assert!(r.property(e, "source").is_ok());
    }
    #[test]
    fn source_projection_replays_across_all_library_representations() {
        use crate::{libcache::LibraryCache, prepared::PreparedLibrary};
        use std::sync::Arc;
        let mut library = Model::new();
        library.add_library_source("lib.kerml", "standard library package L {class A;}");
        library.record_library_cache();
        ResolvedModel::build(&library);
        let cache =
            LibraryCache::from_bytes(&library.take_recorded_library_cache().unwrap().to_bytes())
                .unwrap();
        let prepared = library.prepare_library().unwrap();
        let decoded =
            Arc::new(PreparedLibrary::from_bytes(&prepared.to_bytes(61).unwrap(), 61).unwrap());
        let mut expected = None;
        for mode in 0..4 {
            let mut model = Model::new();
            match mode {
                2 => Arc::clone(&prepared).install(&mut model).unwrap(),
                3 => Arc::clone(&decoded).install(&mut model).unwrap(),
                _ => {
                    model.add_library_source("lib.kerml", "standard library package L {class A;}");
                    if mode == 1 {
                        model.set_library_cache(cache.clone());
                    }
                }
            }
            model.add_source("source.kerml", "feature x featured by L::A;");
            let mut r = ResolvedModel::build(&model);
            let e = relation(&r);
            let x = r.resolve_qualified("x").unwrap();
            let ids: Vec<_> = r.user_elements().map(|e| r.element_id(e)).collect();
            if let Some(expected) = &expected {
                assert_eq!(&ids, expected);
            } else {
                expected = Some(ids);
            }
            let expected = json!({"@id":r.element_id(x).to_string()});
            aliases(&mut r, e, expected);
        }
    }
}

#[cfg(test)]
#[path = "definition_usage_tests.rs"]
mod definition_usage_tests;
