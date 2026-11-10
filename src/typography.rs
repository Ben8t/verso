use crate::{UseGeistSans, UseGeistSerif, UseMenlo, Verso};
use gpui::{Context, Window};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WritingFont {
    GeistSans,
    GeistSerif,
    #[default]
    #[serde(other)]
    Menlo,
}

impl WritingFont {
    pub fn family(self) -> &'static str {
        match self {
            Self::Menlo => "Menlo",
            Self::GeistSans => "Geist",
            Self::GeistSerif => "Geist Serif",
        }
    }
}

/// Register embedded fonts for this process only; no system installation needed.
pub fn register_fonts(cx: &gpui::App) {
    cx.text_system()
        .add_fonts(vec![
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.otf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Bold.otf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Italic.otf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Geist-BoldItalic.otf")),
            std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/GeistSerif-Regular.ttf")),
        ])
        .expect("Could not load bundled Geist fonts");
}

impl Verso {
    pub(crate) fn use_geist_sans(
        &mut self,
        _: &UseGeistSans,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_writing_font(WritingFont::GeistSans, cx);
    }

    pub(crate) fn use_geist_serif(
        &mut self,
        _: &UseGeistSerif,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_writing_font(WritingFont::GeistSerif, cx);
    }

    pub(crate) fn use_menlo(&mut self, _: &UseMenlo, _: &mut Window, cx: &mut Context<Self>) {
        self.set_writing_font(WritingFont::Menlo, cx);
    }

    fn set_writing_font(&mut self, font: WritingFont, cx: &mut Context<Self>) {
        if self.library.writing_font != font {
            self.library.writing_font = font;
            self.persist();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WritingFont;
    use crate::document::Library;

    #[test]
    fn legacy_libraries_keep_the_original_font_and_new_choices_round_trip() {
        let mut value = serde_json::to_value(Library::default()).unwrap();
        value.as_object_mut().unwrap().remove("writing_font");
        let mut library: Library = serde_json::from_value(value).unwrap();
        assert_eq!(library.writing_font, WritingFont::Menlo);
        for font in [
            WritingFont::GeistSans,
            WritingFont::GeistSerif,
            WritingFont::Menlo,
        ] {
            library.writing_font = font;
            let saved = serde_json::to_vec(&library).unwrap();
            let restored: Library = serde_json::from_slice(&saved).unwrap();
            assert_eq!(restored.writing_font, font);
            assert_eq!(restored.draft().text, library.draft().text);
        }
        assert_eq!(
            serde_json::from_str::<WritingFont>("\"future_font\"").unwrap(),
            WritingFont::Menlo
        );
    }
}
