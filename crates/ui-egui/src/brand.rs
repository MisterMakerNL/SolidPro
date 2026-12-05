//! SolidPro: the app's name and mark where the app draws them itself (the app bar, the start-up
//! window, a view window's title bar, the window title). A build with `SOLIDPRO_BRAND=1` (the
//! release builds) shows SolidPro's; other builds, the tests among them, keep SolidCraft's.

/// The app's name: `SolidPro` in a branded build, `SolidCraft` otherwise (`build.rs`).
pub const NAME: &str = env!("APP_BRAND_NAME");

/// Whether this is a SolidPro build.
pub const SOLIDPRO: bool = matches!(NAME.as_bytes(), b"SolidPro");

/// The pixel size the SolidPro mark is drawn at, sharp on screens up to 3x.
const MARK_PIXELS: usize = 64;

/// Paints the app's mark centred on `c`, the height of SolidCraft's mark.
pub fn mark(p: &egui::Painter, c: egui::Pos2) {
    match SOLIDPRO.then(|| solidpro_mark(p.ctx())).flatten() {
        Some(texture) => {
            let rect = egui::Rect::from_center_size(c, egui::Vec2::splat(20.0));
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            p.image(texture.id(), rect, uv, egui::Color32::WHITE);
        }
        None => solidcraft_look::glyphs::brand_mark(p, c),
    }
}

/// The SolidPro mark as a texture, drawn once per window context; none when it can't be drawn.
fn solidpro_mark(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("sc_solidpro_mark");
    if let Some(texture) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let pixels = solidcraft_viewport::app_icon::rgba(MARK_PIXELS).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied([MARK_PIXELS, MARK_PIXELS], &pixels);
    let texture = ctx.load_texture("solidpro_mark", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}
