use crate::{
    PageFull, PageMedium, PageNarrow, PageWide, UseGeistSans, UseGeistSerif, UseMenlo,
    UseNewsreader, Verso,
};
use gpui::{Context, Window};
use serde::{Deserialize, Serialize};

/// Brand faces. Newsreader carries reading and titles; Geist Mono carries the interface.
pub const READING: &str = "Newsreader 16pt";
pub const DISPLAY: &str = "Newsreader 72pt";
pub const INTERFACE: &str = "Geist Mono";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WritingFont {
    Newsreader,
    GeistSans,
    GeistSerif,
    #[default]
    #[serde(other)]
    Menlo,
}

impl WritingFont {
    pub fn family(self) -> &'static str {
        match self {
            Self::Newsreader => READING,
            Self::Menlo => "Menlo",
            Self::GeistSans => "Geist",
            Self::GeistSerif => "Geist Serif",
        }
    }

    /// Face for draft titles: a display cut where the family has one.
    pub fn display(self) -> &'static str {
        match self {
            Self::Newsreader => DISPLAY,
            other => other.family(),
        }
    }

    /// Body size in pixels; each face is tuned to a similar apparent size.
    pub fn size(self) -> f32 {
        match self {
            Self::Newsreader => 19.,
            Self::GeistSerif => 18.,
            Self::GeistSans => 17.,
            Self::Menlo => 15.,
        }
    }

    pub fn leading(self) -> f32 {
        match self {
            Self::Newsreader => 1.58,
            Self::GeistSerif | Self::GeistSans => 1.62,
            Self::Menlo => 1.75,
        }
    }
}

/// Register embedded fonts for this process only; no system installation needed.
pub fn register_fonts(cx: &gpui::App) {
    use std::borrow::Cow::Borrowed;
    cx.text_system()
        .add_fonts(vec![
            Borrowed(include_bytes!("../assets/fonts/Geist-Regular.otf")),
            Borrowed(include_bytes!("../assets/fonts/Geist-Bold.otf")),
            Borrowed(include_bytes!("../assets/fonts/Geist-Italic.otf")),
            Borrowed(include_bytes!("../assets/fonts/Geist-BoldItalic.otf")),
            Borrowed(include_bytes!("../assets/fonts/GeistSerif-Regular.ttf")),
            Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.otf")),
            Borrowed(include_bytes!("../assets/fonts/GeistMono-Medium.otf")),
            Borrowed(include_bytes!("../assets/fonts/Newsreader16pt-Regular.ttf")),
            Borrowed(include_bytes!("../assets/fonts/Newsreader16pt-Italic.ttf")),
            Borrowed(include_bytes!("../assets/fonts/Newsreader16pt-Medium.ttf")),
            Borrowed(include_bytes!(
                "../assets/fonts/Newsreader16pt-SemiBold.ttf"
            )),
            Borrowed(include_bytes!(
                "../assets/fonts/Newsreader16pt-SemiBoldItalic.ttf"
            )),
            Borrowed(include_bytes!("../assets/fonts/Newsreader72pt-Medium.ttf")),
        ])
        .expect("Could not load bundled fonts");
}

impl Verso {
    pub(crate) fn use_newsreader(
        &mut self,
        _: &UseNewsreader,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_writing_font(WritingFont::Newsreader, cx);
    }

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

    pub(crate) fn set_writing_font(&mut self, font: WritingFont, cx: &mut Context<Self>) {
        if self.library.writing_font != font {
            self.library.writing_font = font;
            self.persist();
            cx.notify();
        }
    }
}

/// How wide the body text runs, set from View → Page Width. Left-aligned in every case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageWidth {
    Narrow,
    #[default]
    Medium,
    Wide,
    Full,
}

impl PageWidth {
    /// Body measure in pixels at 100% zoom; `None` fills the window.
    pub fn measure(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(560.),
            Self::Medium => Some(680.),
            Self::Wide => Some(840.),
            Self::Full => None,
        }
    }
}

impl Verso {
    pub(crate) fn set_page_width(&mut self, width: PageWidth, cx: &mut Context<Self>) {
        if self.library.page_width != width {
            self.library.page_width = width;
            self.persist();
        }
        cx.notify();
    }
    pub(crate) fn page_narrow(&mut self, _: &PageNarrow, _: &mut Window, cx: &mut Context<Self>) {
        self.set_page_width(PageWidth::Narrow, cx);
    }
    pub(crate) fn page_medium(&mut self, _: &PageMedium, _: &mut Window, cx: &mut Context<Self>) {
        self.set_page_width(PageWidth::Medium, cx);
    }
    pub(crate) fn page_wide(&mut self, _: &PageWide, _: &mut Window, cx: &mut Context<Self>) {
        self.set_page_width(PageWidth::Wide, cx);
    }
    pub(crate) fn page_full(&mut self, _: &PageFull, _: &mut Window, cx: &mut Context<Self>) {
        self.set_page_width(PageWidth::Full, cx);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_width_defaults_to_medium_and_round_trips() {
        use super::PageWidth;
        let mut value = serde_json::to_value(Library::default()).unwrap();
        value.as_object_mut().unwrap().remove("page_width");
        let mut library: Library = serde_json::from_value(value).unwrap();
        assert_eq!(library.page_width, PageWidth::Medium);
        for width in [PageWidth::Narrow, PageWidth::Medium, PageWidth::Wide, PageWidth::Full] {
            library.page_width = width;
            let restored: Library =
                serde_json::from_slice(&serde_json::to_vec(&library).unwrap()).unwrap();
            assert_eq!(restored.page_width, width);
        }
    }

    use super::WritingFont;
    use crate::document::Library;

    #[test]
    fn legacy_libraries_keep_the_original_font_and_new_choices_round_trip() {
        let mut value = serde_json::to_value(Library::default()).unwrap();
        value.as_object_mut().unwrap().remove("writing_font");
        let mut library: Library = serde_json::from_value(value).unwrap();
        assert_eq!(library.writing_font, WritingFont::Menlo);
        for font in [
            WritingFont::Newsreader,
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
        assert_eq!(Library::default().writing_font, WritingFont::Newsreader);
    }

    #[test]
    fn libraries_from_before_the_brand_switch_to_newsreader_once() {
        let mut value = serde_json::to_value(Library::default()).unwrap();
        value["writing_font"] = "menlo".into();
        value.as_object_mut().unwrap().remove("design_revision");
        let mut library: Library = serde_json::from_value(value).unwrap();
        library.adopt_design();
        assert_eq!(library.writing_font, WritingFont::Newsreader);
        library.writing_font = WritingFont::Menlo;
        library.adopt_design();
        assert_eq!(library.writing_font, WritingFont::Menlo);
    }
}
