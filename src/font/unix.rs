use std::sync::Arc;

use egui::{
    FontData,
    FontDefinitions,
    FontFamily,
};
use fontconfig::Pattern;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FontError {
    #[error("Fontconfig failed to initalize")]
    Initialize,

    #[error("Pattern does not have an associated Path")]
    InvalidPattern,

    #[error("Error reading font contents")]
    Io(#[from] std::io::Error),
}

pub fn load_system_fonts() -> Result<FontDefinitions, FontError> {
    let mut fonts = FontDefinitions::default();

    let Some(fc) = fontconfig::Fontconfig::new() else {
        return Err(FontError::Initialize);
    };

    // Default font
    let mut pattern = Pattern::new(&fc);
    let font_set = pattern.sort_fonts(true);
    for font in font_set.iter() {
        let font_index = font.face_index().ok_or(FontError::InvalidPattern)?;
        let path = font.filename().ok_or(FontError::InvalidPattern)?;

        let name = font.name().ok_or(FontError::InvalidPattern)?;
        let family = font
            .get_string(fontconfig::FC_FAMILY)
            .ok_or(FontError::InvalidPattern)?;

        let width = font
            .get_int(fontconfig::FC_SPACING)
            .unwrap_or(fontconfig::FC_PROPORTIONAL);
        let font_family = match width {
            fontconfig::FC_PROPORTIONAL => FontFamily::Proportional,
            fontconfig::FC_MONO => FontFamily::Monospace,
            _ => FontFamily::Name(Arc::from(family)),
        };

        if !matches!(font.format(), Ok(fontconfig::FontFormat::TrueType)) {
            continue;
        }

        fonts
            .families
            .entry(font_family)
            .or_default()
            .push(name.to_string());
        fonts.font_data.insert(
            name.to_string(),
            Arc::new(FontData {
                index: u32::try_from(font_index).expect("Font Index is greater than i32::MAX"),
                ..FontData::from_owned(std::fs::read(path)?)
            }),
        );
    }

    Ok(fonts)
}
