//! A design can save its `kind` (#22732): `"part"`, `"assembly"`, `"drawing"`, `"sheet_metal"`,
//! `"weldment"` or `"standard_part"`. A part holds no components; an assembly makes no bodies of
//! its own, only holds parts (linked designs, imported files, standard parts, gears), their
//! placements and joints, sketches and construction geometry; a drawing holds only linked
//! designs, their placements and its drawings; a sheet metal part holds part and sheet metal
//! features; a weldment holds what an assembly holds and makes bodies only from weldment features;
//! a standard part holds what a part holds and is protected from edits (`crate::file_kind`). Each
//! kind is saved as its own file type (`.scprt`, `.scasm`, `.scdrw`, `.scsht`, `.scwld`, `.scstd`),
//! the same container as `.sc` inside. The key is written only when a kind is set. Older designs
//! have none and open as hybrid designs (`.sc`), which hold anything, as before, so nothing is
//! rewritten. The last release does not know the key or the file types: it opens such a design,
//! renamed to `.sc`, with a warning about the newer format, builds everything as a hybrid design,
//! and keeps the key when it saves.
