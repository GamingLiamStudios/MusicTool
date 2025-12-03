use std::{
    ops::Range,
    sync::Arc,
};

use egui::{
    FontData,
    FontDefinitions,
    FontFamily,
};
use rangemap::RangeSet;
use thiserror::Error;
use windows::{
    Win32::{
        Globalization::GetUserDefaultLocaleName,
        Graphics::DirectWrite::{
            self,
            DWRITE_UNICODE_RANGE,
        },
        System::SystemServices::LOCALE_NAME_MAX_LENGTH,
    },
    core::{
        Interface,
        PCWSTR,
    },
};

#[derive(Debug, Error)]

pub enum FontError {
    #[error("Windows API returned an Error")]
    Windows(#[from] windows::core::Error),

    #[error("Failed to obtain System font collection")]
    Collection,

    #[error("Conversion from UTF16 to Rust String Failed")]
    InvalidString(#[from] std::string::FromUtf16Error),
}

// FIXME: Use less lines
#[allow(clippy::too_many_lines)]
pub fn load_system_fonts() -> Result<FontDefinitions, FontError> {
    let mut fonts = FontDefinitions::default();

    unsafe {
        let factory: DirectWrite::IDWriteFactory =
            DirectWrite::DWriteCreateFactory(DirectWrite::DWRITE_FACTORY_TYPE_SHARED)?;

        let mut font_collection: Option<DirectWrite::IDWriteFontCollection> = None;
        factory.GetSystemFontCollection(std::ptr::from_mut(&mut font_collection), false)?;
        let Some(font_collection) = font_collection else {
            return Err(FontError::Collection);
        };

        let mut locale_buf = [0u16; LOCALE_NAME_MAX_LENGTH as usize];
        let _ = GetUserDefaultLocaleName(&mut locale_buf);
        let locale_name = PCWSTR::from_raw(locale_buf.as_mut_ptr());

        let mut available_fonts = 0;
        let mut global_unicode_range = RangeSet::new();
        for index in 0..font_collection.GetFontFamilyCount() {
            let family = font_collection.GetFontFamily(index)?;
            let family_name = get_family_name(&family, locale_name)?;

            available_fonts += family.GetFontCount();

            let mut family_fonts = Vec::new();

            for font_index in 0..family.GetFontCount() {
                let font = family.GetFont(font_index)?;

                let Some(name) = get_informational_string(
                    &font,
                    DirectWrite::DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME,
                    locale_name,
                )?
                else {
                    tracing::warn!("A SystemFont doesn't have an associated PostScript name");
                    continue;
                };

                let font_face: DirectWrite::IDWriteFontFace1 = font.CreateFontFace()?.cast()?;
                let font_index = font_face.GetIndex();

                let range = codepoint_rangeset(&font_face)?;

                let mut new_coverage = range.clone();
                for r in global_unicode_range.iter() {
                    new_coverage.remove(r.clone());
                }

                if new_coverage.is_empty() {
                    continue;
                }

                global_unicode_range = global_unicode_range.union(&range).collect();

                let mut num_files = 0;
                font_face.GetFiles(std::ptr::from_mut(&mut num_files), None)?;
                let Ok(num_files_usize) = usize::try_from(num_files) else {
                    panic!("Font {name} has more than usize::MAX files associated");
                };

                let mut font_files = vec![None; num_files_usize];
                font_face.GetFiles(
                    std::ptr::from_mut(&mut num_files),
                    Some(font_files.as_mut_ptr()),
                )?;

                if font_files.len() > 1 {
                    tracing::warn!("Font {name} has more than 1 associated file");
                }

                for font_file in font_files {
                    let Some(font_file) = font_file else {
                        continue;
                    };

                    let mut reference_key_data = std::ptr::null_mut();
                    let mut reference_key_len = 0;
                    font_file.GetReferenceKey(
                        std::ptr::from_mut(&mut reference_key_data),
                        std::ptr::from_mut(&mut reference_key_len),
                    )?;

                    let loader = font_file.GetLoader()?;
                    let stream =
                        loader.CreateStreamFromKey(reference_key_data, reference_key_len)?;

                    let bytes = stream.GetFileSize()?;

                    let mut fragment_start = std::ptr::null_mut();
                    let mut fragment_ctx = std::ptr::null_mut();
                    stream.ReadFileFragment(
                        std::ptr::from_mut(&mut fragment_start),
                        0,
                        bytes,
                        std::ptr::from_mut(&mut fragment_ctx),
                    )?;

                    let Ok(bytes) = usize::try_from(bytes) else {
                        panic!("Font {name} has a file with more than usize::MAX bytes");
                    };

                    let slice = std::slice::from_raw_parts(fragment_start.cast(), bytes);
                    fonts.font_data.insert(
                        name.clone(),
                        Arc::new(FontData {
                            index: font_index,
                            ..FontData::from_owned(slice.to_vec())
                        }),
                    );

                    stream.ReleaseFileFragment(fragment_ctx);
                }

                family_fonts.push(name);

                // Detect if Monospaced or Proportional
                let font_family = if font_face.IsMonospacedFont().as_bool() {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                };

                fonts
                    .families
                    .entry(font_family)
                    .or_default()
                    .append(&mut family_fonts);
            }

            if !family_fonts.is_empty() {
                fonts
                    .families
                    .entry(FontFamily::Name(Arc::from(family_name)))
                    .or_default()
                    .append(&mut family_fonts);
            }
        }

        tracing::debug!(loaded_fonts = fonts.font_data.len(), available_fonts);
    }

    Ok(fonts)
}

fn codepoint_rangeset(font: &DirectWrite::IDWriteFontFace1) -> Result<RangeSet<u32>, FontError> {
    unsafe {
        let mut num_ranges = 0;
        _ = font.GetUnicodeRanges(None, std::ptr::from_mut(&mut num_ranges));
        let num_ranges_usize =
            usize::try_from(num_ranges).expect("More than usize::MAX ranges in Unicode Set");

        let mut ranges = vec![DirectWrite::DWRITE_UNICODE_RANGE::default(); num_ranges_usize];
        font.GetUnicodeRanges(Some(&mut ranges), std::ptr::from_mut(&mut num_ranges))?;

        Ok(ranges
            .iter()
            .map(|&DWRITE_UNICODE_RANGE { first, last }| Range {
                start: first,
                end:   last + 1,
            })
            .collect::<RangeSet<_>>())
    }
}

fn get_family_name(
    family: &DirectWrite::IDWriteFontFamily,
    locale_name: PCWSTR,
) -> Result<String, FontError> {
    unsafe {
        let family_names = family.GetFamilyNames()?;
        let mut family_name_index = 0;
        let mut exists = windows::core::BOOL::default();
        family_names.FindLocaleName(
            locale_name,
            std::ptr::from_mut(&mut family_name_index),
            std::ptr::from_mut(&mut exists),
        )?;

        if !exists.as_bool() {
            family_name_index = 0; // Default to first entry
        }

        let family_name_len = usize::try_from(family_names.GetStringLength(family_name_index)?)
            .expect("Family Name Length greater than usize::MAX");
        let mut family_name_buf = vec![0u16; family_name_len + 1].into_boxed_slice();
        family_names.GetString(family_name_index, &mut family_name_buf)?;

        Ok(String::from_utf16(&family_name_buf[..family_name_len])?)
    }
}

fn get_informational_string(
    font: &DirectWrite::IDWriteFont,
    id: DirectWrite::DWRITE_INFORMATIONAL_STRING_ID,
    locale: PCWSTR,
) -> Result<Option<String>, FontError> {
    unsafe {
        let mut strings = None;
        let mut exists = windows::core::BOOL::default();

        font.GetInformationalStrings(
            id,
            std::ptr::from_mut(&mut strings),
            std::ptr::from_mut(&mut exists),
        )?;

        if !exists.as_bool() {
            return Ok(None);
        }
        let Some(strings) = strings else {
            return Ok(None);
        };

        let mut index = 0;
        strings.FindLocaleName(
            locale,
            std::ptr::from_mut(&mut index),
            std::ptr::from_mut(&mut exists),
        )?;

        if !exists.as_bool() {
            index = 0; // Default to first entry
        }

        let length = usize::try_from(strings.GetStringLength(index)?)
            .expect("Family Name Length greater than usize::MAX");
        let mut buffer = vec![0u16; length + 1].into_boxed_slice();
        strings.GetString(index, &mut buffer)?;

        Ok(Some(String::from_utf16(&buffer[..length])?))
    }
}
