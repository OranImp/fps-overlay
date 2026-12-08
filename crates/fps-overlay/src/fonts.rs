//! The overlay's built-in typefaces (SIL Open Font License), each a stack of Regular and Bold
//! with fixed-width digits. The interface itself uses the system fonts.

use cpui::{FontKind, FontSet, FontSpec, FontStack};
use fps_core::settings::OverlayFont;

macro_rules! font {
    ($file:literal) => {
        FontSpec::Bytes(include_bytes!(concat!("../assets/fonts/", $file)))
    };
}

fn files(font: OverlayFont) -> [FontSpec; 2] {
    match font {
        OverlayFont::JetBrainsMono => [
            font!("JetBrainsMono-Regular.ttf"),
            font!("JetBrainsMono-Bold.ttf"),
        ],
        OverlayFont::Inter => [font!("Inter-Regular.ttf"), font!("Inter-Bold.ttf")],
        OverlayFont::Rajdhani => [font!("Rajdhani-Regular.ttf"), font!("Rajdhani-Bold.ttf")],
        OverlayFont::Orbitron => [font!("FOOrbital-Regular.ttf"), font!("FOOrbital-Bold.ttf")],
    }
}

/// The fonts of all windows: system interface fonts with Simplified Chinese glyph forms, plus
/// one custom stack per overlay typeface, in the order of [`OverlayFont::ALL`].
pub fn font_set() -> FontSet {
    let mut set = FontSet::default();
    set.cjk_language = Some("zh-cn".into());
    for font in OverlayFont::ALL {
        set.add(FontStack::proportional(files(font).into()));
    }
    set
}

/// The kind of text that draws with `font`.
pub fn kind(font: OverlayFont) -> FontKind {
    FontKind::Custom(font.index())
}
