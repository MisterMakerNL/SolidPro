//! File kinds (#22732): a design that says what it is (a part, an assembly, a drawing, a sheet
//! metal part, a weldment or a standard part) holds only what its kind may hold
//! (`solidcraft_doc::file_kind`), and is saved as its kind's file type.
//!
//! Two checks keep it so:
//! - [`refusal`] greys out, with the reason as the tooltip, the commands whose job is to add what
//!   the kind may not hold (Insert Component in a part, Extrude in an assembly). It is a list,
//!   so the ribbon, menus and `find_commands` can say so before anything runs.
//! - [`refuse_breach`] runs after every undoable command and refuses one that left the design
//!   holding something new its kind may not, whatever the command was (a paste, a plugin, a
//!   script). The refused command leaves the design as it was.
//!
//! A standard part is protected: unless the session allows editing standard parts, every command
//! that would change it is greyed out, and any change is refused.

use serde_json::Value;
use solidcraft_doc::Document;
use solidcraft_doc::file_kind::{FileKind, KindBreach};

use super::CommandSpec;
use crate::params::bad;
use crate::schema::file_kind::{DocumentKindParams, DocumentKindResult};
use crate::schema::{TypedContract, output_schema_for};
use crate::{EngineError, Result, Session};

const KIND_CONTRACT: TypedContract<DocumentKindParams> = TypedContract::new();

pub static COMMANDS: &[CommandSpec] = &[CommandSpec::new("document.kind", "Design Kind", crate::checked!("document.kind", document_kind))
    .icon("settings")
    .contract(&KIND_CONTRACT)
    .output(output_schema_for::<DocumentKindResult>)
    .params("kind: part|assembly|drawing|sheet_metal|weldment|standard_part|hybrid (a part holds no components; an assembly makes no bodies of its own; a drawing holds only linked designs (Insert Design), their placements and its drawings; a sheet metal part holds part and sheet metal features; a weldment holds what an assembly holds and makes bodies only from weldment features; a standard part is a part protected from edits; a hybrid design holds anything) → kind, file_stem, extension")];

/// The id of a design without a kind.
const HYBRID: &str = "hybrid";

/// Why a part refuses the commands that add components, placements or joints.
const PART_REFUSES: &str = "Parts can't hold components. Make an assembly for this.";
/// Why an assembly refuses the commands that make bodies.
const ASSEMBLY_REFUSES: &str = "Assemblies can't make bodies. Make a part and insert it.";
/// Why a drawing refuses the commands that add a model of its own.
const DRAWING_REFUSES: &str = "Drawings hold only linked parts. Insert a saved design instead.";
/// Why a sheet metal part refuses the weldment commands.
const SHEET_METAL_REFUSES: &str = "Sheet metal parts hold no weldment features. Make a weldment for this.";
/// Why a weldment refuses the commands that make other bodies.
const WELDMENT_REFUSES: &str = "Weldments make bodies only from frame members, plates and gussets. Make a part and insert it.";
/// Why a standard part refuses every change while editing standard parts is off.
const STANDARD_PART_REFUSES: &str = "Standard parts are protected. Turn on Allow editing standard parts in Preferences to change one.";

/// Commands that add a component that is not a linked design: greyed out in a drawing, which
/// holds linked designs only (Insert Design).
const ADD_OWN_COMPONENTS: &[&str] = &[
    "component.create",
    "component.extract",
    "component.from_bodies",
    "component.paste_new",
    "file.insert_gerber",
    "file.insert_mesh",
    "file.insert_step",
    "gear.insert",
    "parts.fastener",
    "parts.insert",
];

/// The weldment commands: what a weldment makes its bodies with, and what a sheet metal part
/// refuses. A command id ending in `.` stands for every command it starts.
const WELDMENT_COMMANDS: &[&str] = &[
    "frame.cope",
    "frame.end_cap",
    "frame.end_plate",
    "frame.gusset",
    "frame.member",
    "frame.multi_trim",
    "frame.plate",
    "frame.remove_member",
    "frame.rotate_member",
    "frame.trim",
];

/// Commands whose job is to add a component, a placement or a joint: greyed out in a part.
const ADD_COMPONENTS: &[&str] = &[
    "assembly.constraint.create",
    "component.create",
    "component.extract",
    "component.from_bodies",
    "component.insert_design",
    "component.paste_from_design",
    "component.paste_new",
    "component.replace_with_link",
    "contact.create",
    "explode.create",
    "file.insert_gerber",
    "file.insert_mesh",
    "file.insert_step",
    "gear.insert",
    "joint.as_built",
    "joint.cam",
    "joint.create",
    "joint.gear",
    "joint.motion_link",
    "joint.rack_pinion",
    "joint.rigid_group",
    "joint.screw",
    "motion.study",
    "occurrence.copy",
    "parts.fastener",
    "parts.insert",
];

/// Commands whose job is to make or change a body: greyed out in an assembly, unless a part it
/// holds is the active component. A command id ending in `.` stands for every command it starts.
const MAKE_BODIES: &[&str] = &[
    "form.pipe",
    "form.prototype.create",
    "form.surface",
    "frame.cope",
    "frame.end_cap",
    "frame.end_plate",
    "frame.gusset",
    "frame.member",
    "frame.multi_trim",
    "frame.plate",
    "frame.trim",
    "mesh.convert",
    "mesh.reduce",
    "plastic.boss",
    "plastic.lip",
    "plastic.rest",
    "plastic.snap_fit",
    "sheet.bead",
    "sheet.convert",
    "sheet.corner_join",
    "sheet.flange",
    "sheet.fold",
    "sheet.hem",
    "sheet.jog",
    "sheet.path_flange",
    "sheet.perforate",
    "sheet.recognize",
    "sheet.refold",
    "sheet.tab",
    "sheet.unfold",
    "solid.",
    "surface.",
];

/// Commands of [`MAKE_BODIES`]' prefixes that only read: never greyed out.
const READ_ONLY: &[&str] = &["surface.midsurface_analyze"];

fn listed(list: &[&str], id: &str) -> bool {
    list.iter().any(|entry| if entry.ends_with('.') { id.starts_with(entry) } else { *entry == id })
}

/// Does `spec` change the design: an undoable command with edit authority?
fn changes_design(spec: &CommandSpec) -> bool {
    spec.undoable && spec.effect == craft_plugin::Effect::Edit
}

/// Why this design's kind refuses `spec`, as the greyed-out command's tooltip says it: none for a
/// hybrid design, or for a command the kind allows.
pub(crate) fn refusal(s: &Session, spec: &CommandSpec) -> Option<&'static str> {
    let makes_bodies = listed(MAKE_BODIES, spec.id) && !READ_ONLY.contains(&spec.id);
    match s.doc.kind? {
        FileKind::StandardPart if !s.standard_parts_editable && changes_design(spec) => Some(STANDARD_PART_REFUSES),
        FileKind::Part | FileKind::StandardPart => listed(ADD_COMPONENTS, spec.id).then_some(PART_REFUSES),
        FileKind::SheetMetal if listed(WELDMENT_COMMANDS, spec.id) => Some(SHEET_METAL_REFUSES),
        FileKind::SheetMetal => listed(ADD_COMPONENTS, spec.id).then_some(PART_REFUSES),
        FileKind::Assembly => (makes_bodies && !s.doc.is_part_component(s.active_component)).then_some(ASSEMBLY_REFUSES),
        FileKind::Weldment => {
            let other = makes_bodies && !listed(WELDMENT_COMMANDS, spec.id);
            (other && !s.doc.is_part_component(s.active_component)).then_some(WELDMENT_REFUSES)
        }
        FileKind::Drawing => (listed(ADD_OWN_COMPONENTS, spec.id) || makes_bodies).then_some(DRAWING_REFUSES),
    }
}

/// Refuse a change that leaves the design holding something new its kind may not, naming it, or
/// any change to a standard part while `standard_parts_editable` is off. What the design held
/// before (a damaged file, or one a newer release wrote) is left as it is, so such a design can
/// still be edited and cleaned up.
pub(crate) fn refuse_breach(before: &Document, after: &Document, standard_parts_editable: bool) -> Result<()> {
    if before.kind == Some(FileKind::StandardPart) && !standard_parts_editable {
        return Err(EngineError::Other(STANDARD_PART_REFUSES.into()));
    }
    if after.kind.is_none() {
        return Ok(());
    }
    let held = after.kind_breaches();
    let was = if before.kind == after.kind { before.kind_breaches() } else { Vec::new() };
    match held.iter().find(|breach| !was.contains(breach)) {
        Some(breach) => Err(EngineError::Other(breach_message(after, breach))),
        None => Ok(()),
    }
}

fn breach_message(doc: &Document, breach: &KindBreach) -> String {
    let name = doc.kind_breach_name(breach);
    match (doc.kind, breach) {
        (Some(FileKind::Drawing), KindBreach::Component(_)) => format!("{DRAWING_REFUSES} (`{name}` is not linked)"),
        (Some(FileKind::Drawing), KindBreach::Feature(_)) => format!("{DRAWING_REFUSES} (`{name}` makes a body)"),
        (Some(FileKind::SheetMetal), KindBreach::Feature(_)) => format!("{SHEET_METAL_REFUSES} (`{name}` is a weldment feature)"),
        (Some(FileKind::Weldment), KindBreach::Feature(_)) => format!("{WELDMENT_REFUSES} (`{name}` makes a body)"),
        (_, KindBreach::Component(_)) => format!("{PART_REFUSES} (`{name}` is a component)"),
        (_, KindBreach::Feature(_)) => format!("{ASSEMBLY_REFUSES} (`{name}` makes a body)"),
    }
}

/// The kind's id, `hybrid` for none.
fn kind_id(kind: Option<FileKind>) -> &'static str {
    kind.map_or(HYBRID, FileKind::id)
}

/// The kind an id names, `hybrid` naming none; the message a bad id is refused with.
pub(crate) fn parse_kind(cmd: &str, id: &str) -> Result<Option<FileKind>> {
    if id.trim().eq_ignore_ascii_case(HYBRID) {
        return Ok(None);
    }
    FileKind::parse(id)
        .map(Some)
        .ok_or_else(|| bad(cmd, format!("kind must be part, assembly, drawing, sheet_metal, weldment, standard_part or hybrid, not `{id}`")))
}

fn document_kind(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "document.kind";
    let id = p
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| bad(cmd, "`kind` must be part, assembly, drawing, sheet_metal, weldment, standard_part or hybrid"))?;
    let kind = parse_kind(cmd, id)?;
    if s.doc.kind != kind {
        let mut probe = (*s.doc).clone();
        probe.kind = kind;
        if let Some(breach) = probe.kind_breaches().first() {
            let name = probe.kind_breach_name(breach);
            let what = match breach {
                KindBreach::Component(_) if kind == Some(FileKind::Drawing) => format!("`{name}` is not a linked design"),
                KindBreach::Component(_) => format!("it holds the component `{name}`"),
                KindBreach::Feature(_) if kind == Some(FileKind::SheetMetal) => format!("`{name}` is a weldment feature"),
                KindBreach::Feature(_) => format!("`{name}` makes a body"),
            };
            // The call is right; the design is what can't be that kind: said plainly, not as a
            // parameter mistake.
            return Err(EngineError::Other(format!("This design can't be {}: {what}.", article(kind))));
        }
        s.doc_mut().kind = kind;
    }
    let reply = DocumentKindResult {
        kind: kind_id(kind).to_string(),
        file_stem: file_stem(&s.doc),
        extension: solidcraft_doc::file_kind::extension_of(kind).to_string(),
        param_warnings: Vec::new(),
    };
    serde_json::to_value(reply).map_err(|e| bad(cmd, e.to_string()))
}

fn article(kind: Option<FileKind>) -> &'static str {
    match kind {
        Some(FileKind::Part) => "a part",
        Some(FileKind::Assembly) => "an assembly",
        Some(FileKind::Drawing) => "a drawing",
        Some(FileKind::SheetMetal) => "a sheet metal part",
        Some(FileKind::Weldment) => "a weldment",
        Some(FileKind::StandardPart) => "a standard part",
        None => "a hybrid design",
    }
}

/// The file name, without folder or extension, Save As offers for the design: its name. Its kind
/// shows in the file type ([`extension`]), not in the name.
pub(crate) fn file_stem(doc: &Document) -> String {
    doc.name.clone()
}

/// The file type the design's kind saves it as: `scprt` for a part, `sc` for a hybrid design.
pub fn extension(doc: &Document) -> &'static str {
    solidcraft_doc::file_kind::extension_of(doc.kind)
}

#[cfg(test)]
#[path = "file_kind_tests.rs"]
mod tests;
