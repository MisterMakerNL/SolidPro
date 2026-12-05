//! File kinds (#22732): a design can say what it is, and then holds only what that kind may
//! hold. A design without a kind is a hybrid design (`.sc`) and holds anything, as every design
//! did before kinds. Each kind has a file type of its own:
//!
//! - A **part** (`.scprt`) holds bodies, features and sketches, and no components (so no
//!   placements and no joints either).
//! - An **assembly** (`.scasm`) holds components, their placements and joints, sketches (a
//!   layout sketch) and construction geometry. It makes no bodies of its own: every body comes
//!   from a component that is a part of its own (a linked design, an imported file, a standard
//!   part or a gear).
//! - A **drawing** (`.scdrw`) holds its drawings and linked designs (Insert Design) with their
//!   placements and joints, sketches and construction geometry. It makes no bodies of its own and
//!   holds no component that is not a linked design or inside one. Its views can only show linked
//!   parts and assemblies.
//! - A **sheet metal** part (`.scsht`) holds what a part holds, sheet metal features among them,
//!   and no weldment features (frame members, plates, gussets, end caps, trims, copes).
//! - A **weldment** (`.scwld`) holds what an assembly holds, and makes bodies from weldment
//!   features only.
//! - A **standard part** (`.scstd`) holds what a part holds. It is protected from edits: the
//!   engine refuses every change unless the host allows editing standard parts.
//!
//! [`Document::kind_breaches`] lists what a design holds that its kind may not. The engine
//! refuses a command that adds to that list; a design that already breaks its kind (a damaged
//! file, or one a newer release wrote) opens as it is and can still be cleaned up.
//!
//! The file type only names the kind for people and file pickers: the kind saved inside the
//! design is the one that counts.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Document, FeatureKind};

/// What a design is. `None` on a [`Document`] is a hybrid design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Part,
    Assembly,
    Drawing,
    SheetMetal,
    Weldment,
    StandardPart,
}

/// The file type of a hybrid design, a design without a kind.
pub const HYBRID_EXTENSION: &str = "sc";

impl FileKind {
    pub const ALL: [FileKind; 6] =
        [FileKind::Part, FileKind::Assembly, FileKind::Drawing, FileKind::SheetMetal, FileKind::Weldment, FileKind::StandardPart];

    /// The id commands and saved designs use: `part`, `assembly`, `drawing`, `sheet_metal`,
    /// `weldment`, `standard_part`.
    pub fn id(self) -> &'static str {
        match self {
            FileKind::Part => "part",
            FileKind::Assembly => "assembly",
            FileKind::Drawing => "drawing",
            FileKind::SheetMetal => "sheet_metal",
            FileKind::Weldment => "weldment",
            FileKind::StandardPart => "standard_part",
        }
    }

    /// The kind an id names (ignoring case and surrounding spaces).
    pub fn parse(id: &str) -> Option<FileKind> {
        let id = id.trim();
        FileKind::ALL.into_iter().find(|kind| kind.id().eq_ignore_ascii_case(id))
    }

    /// The file type a design of this kind is saved as, without the dot: `scprt`, `scasm`,
    /// `scdrw`, `scsht`, `scwld`, `scstd`.
    pub fn extension(self) -> &'static str {
        match self {
            FileKind::Part => "scprt",
            FileKind::Assembly => "scasm",
            FileKind::Drawing => "scdrw",
            FileKind::SheetMetal => "scsht",
            FileKind::Weldment => "scwld",
            FileKind::StandardPart => "scstd",
        }
    }

    /// The kind whose file type `ext` is (without the dot, any case); none for `.sc` and others.
    pub fn of_extension(ext: &str) -> Option<FileKind> {
        FileKind::ALL.into_iter().find(|kind| kind.extension().eq_ignore_ascii_case(ext))
    }

    /// Does this kind hold what a part holds: bodies and features, no components?
    pub fn is_part_like(self) -> bool {
        matches!(self, FileKind::Part | FileKind::SheetMetal | FileKind::StandardPart)
    }
}

/// The file type a design of `kind` is saved as (`sc` for a hybrid design).
pub fn extension_of(kind: Option<FileKind>) -> &'static str {
    kind.map_or(HYBRID_EXTENSION, FileKind::extension)
}

/// Something a design holds that its kind may not.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KindBreach {
    /// A part holds this component, or a drawing one that is not a linked design (by id).
    Component(u64),
    /// An assembly, a drawing or a weldment makes a body with this feature (by id) outside the
    /// parts it holds; a sheet metal part holds this weldment feature.
    Feature(u64),
}

impl Document {
    /// What this design holds that its kind may not (see the module notes), in a stable order:
    /// empty for a hybrid design.
    pub fn kind_breaches(&self) -> Vec<KindBreach> {
        let Some(kind) = self.kind else { return Vec::new() };
        let components = || self.components.iter().map(|c| KindBreach::Component(c.id));
        match kind {
            FileKind::Part | FileKind::StandardPart => components().collect(),
            FileKind::SheetMetal => {
                let weldment = self.features.iter().filter(|f| is_weldment_feature(&f.kind)).map(|f| KindBreach::Feature(f.id));
                components().chain(weldment).collect()
            }
            FileKind::Assembly | FileKind::Weldment => {
                let parts = self.part_components();
                let allowed = |f: &FeatureKind| kind == FileKind::Weldment && is_weldment_feature(f);
                self.features
                    .iter()
                    .filter(|f| !parts.contains(&f.component) && makes_assembly_body(&f.kind) && !allowed(&f.kind))
                    .map(|f| KindBreach::Feature(f.id))
                    .collect()
            }
            FileKind::Drawing => {
                let linked = self.linked_components();
                let components = self.components.iter().filter(|c| !linked.contains(&c.id)).map(|c| KindBreach::Component(c.id));
                let features = self
                    .features
                    .iter()
                    .filter(|f| !linked.contains(&f.component) && makes_assembly_body(&f.kind))
                    .map(|f| KindBreach::Feature(f.id));
                components.chain(features).collect()
            }
        }
    }

    /// What a breach names, for a refusal: a component's or a feature's name.
    pub fn kind_breach_name(&self, breach: &KindBreach) -> &str {
        match breach {
            KindBreach::Component(id) => self.components.iter().find(|c| c.id == *id).map_or("", |c| c.name.as_str()),
            KindBreach::Feature(id) => self.features.iter().find(|f| f.id == *id).map_or("", |f| f.name.as_str()),
        }
    }

    /// Is component `id` a part of its own in an assembly (see [`Document::part_components`])? The
    /// root (0) never is.
    pub fn is_part_component(&self, id: u64) -> bool {
        id != 0 && self.part_components().contains(&id)
    }

    /// The components that are parts of their own in an assembly: linked designs, standard parts
    /// and gears, and every component below one of them.
    fn part_components(&self) -> BTreeSet<u64> {
        self.below(self.links.keys().chain(self.parts.keys()).chain(self.gears.keys()).copied().collect())
    }

    /// The linked designs (Insert Design) and every component below one: all a drawing may hold.
    fn linked_components(&self) -> BTreeSet<u64> {
        self.below(self.links.keys().copied().collect())
    }

    /// `roots` and every component below one of them.
    fn below(&self, roots: BTreeSet<u64>) -> BTreeSet<u64> {
        let mut parts = roots;
        // Depth is bounded by the number of components; a damaged parent loop ends there too.
        for _ in 0..self.components.len() {
            let before = parts.len();
            parts.extend(self.components.iter().filter(|c| parts.contains(&c.parent)).map(|c| c.id).collect::<Vec<_>>());
            if parts.len() == before {
                break;
            }
        }
        parts
    }
}

/// Is a feature of this kind a weldment feature: a frame member, a member's turn, a trim, a cope,
/// an end cap, an end plate, a gusset or a plate?
pub fn is_weldment_feature(kind: &FeatureKind) -> bool {
    matches!(
        kind,
        FeatureKind::FrameMember { .. }
            | FeatureKind::FrameMemberTurn { .. }
            | FeatureKind::FrameTrim { .. }
            | FeatureKind::FrameCope { .. }
            | FeatureKind::FrameEndCap { .. }
            | FeatureKind::FrameEndPlate { .. }
            | FeatureKind::FrameGusset { .. }
            | FeatureKind::FramePlate { .. }
    )
}

/// Does a feature of this kind, in an assembly's own components, make or change a body? Sketches,
/// construction geometry, captured positions and patterns of components don't; an imported file
/// is a part the assembly holds; a feature a newer release wrote is left to that release.
fn makes_assembly_body(kind: &FeatureKind) -> bool {
    match kind {
        FeatureKind::Sketch { .. }
        | FeatureKind::CapturePosition { .. }
        | FeatureKind::Import { .. }
        | FeatureKind::MeshImport { .. }
        | FeatureKind::NewerFileFeature { .. } => false,
        FeatureKind::Pattern { bodies, features, .. } => !bodies.is_empty() || !features.is_empty(),
        kind => !kind.is_construction(),
    }
}

#[cfg(test)]
#[path = "file_kind_tests.rs"]
mod tests;
