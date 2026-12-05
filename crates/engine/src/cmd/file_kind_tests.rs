use serde_json::Value;
use solidcraft_derive::json;
use solidcraft_doc::Document;
use solidcraft_doc::file_kind::FileKind;

use super::{
    ADD_COMPONENTS, ADD_OWN_COMPONENTS, ASSEMBLY_REFUSES, DRAWING_REFUSES, MAKE_BODIES, PART_REFUSES, READ_ONLY, SHEET_METAL_REFUSES,
    STANDARD_PART_REFUSES, WELDMENT_COMMANDS, WELDMENT_REFUSES,
};
use crate::Session;
use crate::cmd::find_command;

fn run(s: &mut Session, cmd: &str, params: Value) -> Value {
    s.execute(cmd, &params).unwrap()
}

fn new_design(kind: &str) -> Session {
    let mut s = Session::new(Document::new("Untitled"));
    run(&mut s, "file.new", json!({"name": "bracket", "kind": kind}));
    s
}

fn refusal(s: &Session, id: &str) -> Option<String> {
    find_command(id).unwrap().disabled_refusal(s)
}

#[test]
fn every_listed_command_is_registered() {
    for id in ADD_COMPONENTS.iter().chain(ADD_OWN_COMPONENTS).chain(WELDMENT_COMMANDS).chain(READ_ONLY) {
        assert!(find_command(id).is_some(), "{id} is not a command");
    }
    for entry in MAKE_BODIES {
        if !entry.ends_with('.') {
            assert!(find_command(entry).is_some(), "{entry} is not a command");
        }
    }
}

#[test]
fn file_new_makes_a_design_of_the_kind() {
    let mut s = Session::new(Document::new("Untitled"));
    let reply = run(&mut s, "file.new", json!({"name": "bracket", "kind": "part"}));
    assert_eq!(reply["kind"], json!("part"));
    assert_eq!(s.doc.kind, Some(FileKind::Part));
    let reply = run(&mut s, "file.new", json!({"name": "lift"}));
    assert!(reply.get("kind").is_none());
    assert_eq!(s.doc.kind, None);
}

#[test]
fn a_bad_kind_leaves_the_open_design_as_it_is() {
    let mut s = new_design("assembly");
    let err = s.execute("file.new", &json!({"name": "other", "kind": "sheet"})).unwrap_err().to_string();
    assert!(err.contains("part, assembly, drawing, sheet_metal, weldment, standard_part or hybrid"), "{err}");
    assert_eq!(s.doc.name, "bracket");
    assert_eq!(s.doc.kind, Some(FileKind::Assembly));
}

#[test]
fn a_part_greys_out_what_adds_components_with_the_reason() {
    let s = new_design("part");
    for id in ["component.create", "component.insert_design", "joint.create", "file.insert_step", "parts.insert"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(PART_REFUSES), "{id}: {why}");
    }
    assert!(refusal(&s, "solid.box").is_none());
    assert!(refusal(&s, "sketch.create").is_none());
}

#[test]
fn an_assembly_greys_out_what_makes_bodies_with_the_reason() {
    let s = new_design("assembly");
    for id in ["solid.box", "solid.extrude", "solid.fillet", "surface.patch", "sheet.flange", "frame.member"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(ASSEMBLY_REFUSES), "{id}: {why}");
    }
    for id in ["component.create", "component.insert_design", "joint.create", "sketch.create", "surface.midsurface_analyze"] {
        assert!(refusal(&s, id).is_none(), "{id} is greyed out");
    }
}

#[test]
fn a_hybrid_design_greys_out_nothing_for_its_kind() {
    let s = new_design("hybrid");
    for id in ADD_COMPONENTS.iter().chain(["solid.box", "surface.patch"].iter()) {
        if let Some(why) = refusal(&s, id) {
            assert!(!why.contains(PART_REFUSES) && !why.contains(ASSEMBLY_REFUSES), "{id}: {why}");
        }
    }
}

#[test]
fn a_part_refuses_a_component_and_keeps_the_design() {
    let mut s = new_design("part");
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10}));
    let features = s.doc.features.len();
    let err = s.execute("component.create", &json!({"name": "Bolt"})).unwrap_err().to_string();
    assert!(err.contains(PART_REFUSES), "{err}");
    assert!(s.doc.components.is_empty());
    assert_eq!(s.doc.features.len(), features);
}

#[test]
fn an_assembly_refuses_a_body_of_its_own_and_keeps_the_design() {
    let mut s = new_design("assembly");
    let err = s.execute("solid.box", &json!({"length": 10, "width": 10, "height": 10})).unwrap_err().to_string();
    assert!(err.contains(ASSEMBLY_REFUSES), "{err}");
    assert!(s.doc.features.is_empty());
    // Layout sketches and components are what an assembly holds.
    run(&mut s, "component.create", json!({"name": "Base"}));
    assert_eq!(s.doc.components.len(), 1);
}

#[test]
fn a_design_that_holds_what_a_kind_may_not_cant_take_that_kind() {
    // A hybrid design with a body can be made a part. A component added while it is hybrid again
    // keeps it from being a part, and the body keeps it from being an assembly.
    let mut s = new_design("hybrid");
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10}));
    run(&mut s, "document.kind", json!({"kind": "part"}));
    assert_eq!(s.doc.kind, Some(FileKind::Part));
    run(&mut s, "document.kind", json!({"kind": "hybrid"}));
    run(&mut s, "component.create", json!({"name": "Bolt"}));
    let err = s.execute("document.kind", &json!({"kind": "part"})).unwrap_err().to_string();
    assert!(err.contains("can't be a part") && err.contains("Bolt"), "{err}");
    let err = s.execute("document.kind", &json!({"kind": "assembly"})).unwrap_err().to_string();
    assert!(err.contains("can't be an assembly"), "{err}");
    assert!(!err.contains("invalid parameters"), "the design refuses, not the call: {err}");
    assert_eq!(s.doc.kind, None);
}

#[test]
fn setting_the_kind_is_one_undo_step() {
    let mut s = new_design("hybrid");
    run(&mut s, "document.kind", json!({"kind": "assembly"}));
    assert_eq!(s.doc.kind, Some(FileKind::Assembly));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.doc.kind, None);
}

/// Save As offers the design's name: the kind shows in the file type, not the name.
#[test]
fn save_as_offers_the_name_and_the_kinds_file_type() {
    for (kind, extension) in [
        ("part", "scprt"),
        ("assembly", "scasm"),
        ("drawing", "scdrw"),
        ("sheet_metal", "scsht"),
        ("weldment", "scwld"),
        ("standard_part", "scstd"),
        ("hybrid", "sc"),
    ] {
        let s = new_design(kind);
        assert_eq!(s.save_as_name(), "bracket", "{kind}");
        assert_eq!(super::extension(&s.doc), extension, "{kind}");
    }
}

#[test]
fn document_kind_replies_the_name_and_file_type() {
    let mut s = new_design("hybrid");
    let reply = run(&mut s, "document.kind", json!({"kind": "part"}));
    assert_eq!((reply["kind"].clone(), reply["file_stem"].clone(), reply["extension"].clone()), (json!("part"), json!("bracket"), json!("scprt")));
    assert!(s.execute("document.kind", &json!({"kind": "sheet"})).is_err());
    assert!(s.execute("document.kind", &json!({})).is_err());
}

/// #22732: a drawing holds linked designs only. Making a body or a component of its own is greyed
/// out with the reason; Insert Design, placements and joints are not. A design that holds a body
/// can't become a drawing, naming it.
#[test]
fn a_drawing_greys_out_what_is_not_a_linked_design() {
    let s = new_design("drawing");
    assert_eq!(s.doc.kind, Some(FileKind::Drawing));
    for id in ["solid.box", "solid.extrude", "component.create", "file.insert_step", "parts.insert"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(DRAWING_REFUSES), "{id}: {why}");
    }
    for id in ["component.insert_design", "joint.create", "sketch.create", "drawing.create"] {
        assert_eq!(refusal(&s, id), None, "{id} is what a drawing does");
    }
    let mut s = new_design("hybrid");
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10}));
    let err = s.execute("document.kind", &json!({"kind": "drawing"})).unwrap_err().to_string();
    assert!(err.contains("can't be a drawing") && err.contains("makes a body"), "{err}");
    assert_eq!(s.doc.kind, None);
}

/// A sheet metal part holds part and sheet metal features: components and weldment commands are
/// greyed out with the reason; modelling and sheet metal commands are not.
#[test]
fn a_sheet_metal_part_greys_out_components_and_weldment_features() {
    let s = new_design("sheet_metal");
    for id in ["frame.member", "frame.gusset", "frame.trim"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(SHEET_METAL_REFUSES), "{id}: {why}");
    }
    for id in ["component.create", "joint.create"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(PART_REFUSES), "{id}: {why}");
    }
    for id in ["solid.box", "solid.extrude", "sheet.flange", "sheet.unfold", "sketch.create"] {
        assert_eq!(refusal(&s, id), None, "{id} is what a sheet metal part does");
    }
}

/// A weldment holds what an assembly holds and makes bodies from weldment features only.
#[test]
fn a_weldment_makes_bodies_only_from_weldment_features() {
    let s = new_design("weldment");
    for id in ["frame.member", "frame.gusset", "frame.end_cap", "component.insert_design", "joint.create"] {
        assert_eq!(refusal(&s, id), None, "{id} is what a weldment does");
    }
    for id in ["solid.box", "solid.extrude", "sheet.flange"] {
        let why = refusal(&s, id).unwrap_or_else(|| panic!("{id} is not greyed out"));
        assert!(why.contains(WELDMENT_REFUSES), "{id}: {why}");
    }
}

/// A standard part is protected: with editing standard parts off, its changing commands are
/// greyed out with the reason and any change is refused, the design kept; with it on, it is
/// edited as a part.
#[test]
fn a_standard_part_is_protected_unless_editing_is_allowed() {
    let mut s = new_design("standard_part");
    let why = refusal(&s, "solid.box").unwrap_or_else(|| panic!("solid.box is not greyed out"));
    assert!(why.contains(STANDARD_PART_REFUSES), "{why}");
    let err = s.execute("solid.box", &json!({"length": 10, "width": 10, "height": 10})).unwrap_err().to_string();
    assert!(err.contains("protected"), "{err}");
    assert!(s.doc.features.is_empty(), "a refused change leaves the design as it was");
    s.standard_parts_editable = true;
    assert_eq!(refusal(&s, "solid.box"), None);
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10}));
    assert_eq!(s.doc.features.len(), 1);
    let why = refusal(&s, "component.create").unwrap_or_else(|| panic!("component.create is not greyed out"));
    assert!(why.contains(PART_REFUSES), "an unlocked standard part is still a part: {why}");
}
