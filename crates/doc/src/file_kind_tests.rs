use super::*;
use crate::{Component, DesignLink, Document};

#[test]
fn kinds_read_their_ids_and_nothing_else() {
    assert_eq!(FileKind::parse("part"), Some(FileKind::Part));
    assert_eq!(FileKind::parse(" Assembly "), Some(FileKind::Assembly));
    assert_eq!(FileKind::parse("Drawing"), Some(FileKind::Drawing));
    assert_eq!(FileKind::parse("sheet_metal"), Some(FileKind::SheetMetal));
    assert_eq!(FileKind::parse("weldment"), Some(FileKind::Weldment));
    assert_eq!(FileKind::parse("standard_part"), Some(FileKind::StandardPart));
    assert_eq!(FileKind::parse("sheet"), None);
    assert_eq!(FileKind::parse(""), None);
    for kind in FileKind::ALL {
        assert_eq!(FileKind::parse(kind.id()), Some(kind));
    }
}

/// Each kind has its own file type, a hybrid design keeps `.sc`, and a file type names its kind
/// back, in any case.
#[test]
fn each_kind_has_its_own_file_type() {
    let types: Vec<&str> = FileKind::ALL.iter().map(|kind| kind.extension()).collect();
    assert_eq!(types, ["scprt", "scasm", "scdrw", "scsht", "scwld", "scstd"]);
    assert_eq!(extension_of(None), "sc");
    for kind in FileKind::ALL {
        assert_eq!(extension_of(Some(kind)), kind.extension());
        assert_eq!(FileKind::of_extension(&kind.extension().to_ascii_uppercase()), Some(kind));
    }
    assert_eq!(FileKind::of_extension("sc"), None);
    assert_eq!(FileKind::of_extension("prt"), None);
}

#[test]
fn a_design_without_a_kind_is_hybrid_and_saves_no_kind() {
    let doc = Document::new("Lift table");
    assert_eq!(doc.kind, None);
    assert!(doc.kind_breaches().is_empty());
    let text = serde_json::to_string(&doc).unwrap();
    assert!(!text.contains("\"kind\""), "{text}");
}

#[test]
fn a_saved_kind_reads_back() {
    for kind in FileKind::ALL {
        let mut doc = Document::new("Bracket");
        doc.kind = Some(kind);
        let text = serde_json::to_string(&doc).unwrap();
        assert!(text.contains(&format!("\"kind\":\"{}\"", kind.id())), "{text}");
        let back: Document = serde_json::from_str(&text).unwrap();
        assert_eq!(back.kind, Some(kind));
    }
}

/// Parts, sheet metal parts and standard parts hold no components; an assembly and a weldment
/// may hold them.
#[test]
fn part_like_kinds_hold_no_components() {
    for kind in FileKind::ALL {
        let mut doc = Document::new("Bracket");
        doc.kind = Some(kind);
        doc.components.push(Component { id: 7, parent: 0, name: "Bolt:1".into(), ..Default::default() });
        let refused = doc.kind_breaches() == [KindBreach::Component(7)];
        assert_eq!(refused, kind.is_part_like() || kind == FileKind::Drawing, "{kind:?}");
    }
}

/// A drawing holds linked designs only: a component of its own is what it may not hold, as a
/// part may not hold one; a linked design and what is below it is what it holds.
#[test]
fn a_drawing_holds_linked_designs_only() {
    let mut doc = Document::new("Bracket drawing");
    doc.kind = Some(FileKind::Drawing);
    doc.components.push(Component { id: 7, parent: 0, name: "Bracket:1".into(), ..Default::default() });
    doc.components.push(Component { id: 8, parent: 7, name: "Inner".into(), ..Default::default() });
    assert_eq!(doc.kind_breaches(), [KindBreach::Component(7), KindBreach::Component(8)], "a component of its own");
    doc.links.insert(7, DesignLink { path: "parts/bracket.scprt".into(), feature: 3, ..Default::default() });
    assert!(doc.kind_breaches().is_empty(), "a linked design, and what is below it, is what a drawing holds");
}
