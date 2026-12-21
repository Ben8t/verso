use serde::{Deserialize, Serialize};
use std::{ops::Range, path::Path};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct Alternative {
    pub id: String,
    pub range: Range<usize>,
    pub current: String,
    pub choices: Vec<String>,
    pub detached: bool,
    #[serde(default)]
    pub active: usize,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Draft {
    pub id: String,
    pub title: String,
    pub text: String,
    pub alternatives: Vec<Alternative>,
    pub dimmed: Vec<Range<usize>>,
    pub stash: Vec<String>,
    #[serde(default)]
    pub source_file: Option<crate::files::SourceFile>,
    #[serde(default)]
    pub lab_marks: Vec<LabMark>,
    #[serde(default)]
    pub lab_hidden: Vec<String>,
    #[serde(default)]
    pub lab_checked: Vec<String>,
    /// Trim versions from earlier builds; read once and retired into Overflow on load.
    #[serde(default, skip_serializing)]
    pub lab_versions: Vec<LabVersion>,
    #[serde(default, skip_serializing)]
    pub lab_active: u8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LabMark {
    pub range: Range<usize>,
    pub quote: String,
    pub reason: String,
    pub kind: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LabVersion {
    pub reduction: u8,
    pub text: String,
    pub alternatives: Vec<Alternative>,
    pub dimmed: Vec<Range<usize>>,
    pub marks: Vec<LabMark>,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub checked: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub writing_font: crate::typography::WritingFont,
    /// Bumped when a new house style should be applied once to existing libraries.
    #[serde(default)]
    pub design_revision: u32,
    /// Writing text zoom, 1.0 = the font's own size. Interface chrome stays fixed.
    #[serde(default = "unit_scale")]
    pub text_scale: f32,
    #[serde(default)]
    pub page_width: crate::typography::PageWidth,
    /// Files opened most recently first, for File → Open Recent.
    #[serde(default)]
    pub recent_files: Vec<std::path::PathBuf>,
    /// Margin stays open across launches once the writer opens it.
    #[serde(default)]
    pub margin_open: bool,
    /// The Margin model chosen in Margin settings; None follows the default.
    #[serde(default)]
    pub margin_model: Option<String>,
    /// How long Margin waits after the last edit, in milliseconds.
    #[serde(default = "default_margin_pause")]
    pub margin_pause_ms: u32,
    pub version: u32,
    pub active: usize,
    pub drafts: Vec<Draft>,
    #[serde(default)]
    pub pending: Option<Pending>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pending {
    pub id: String,
    pub draft: String,
    pub text: String,
    pub range: Range<usize>,
    pub instruction: String,
    #[serde(default)]
    pub task: Option<String>,
    #[serde(default)]
    pub reduction: Option<u8>,
    #[serde(default)]
    pub expected: Option<String>,
}

impl Pending {
    pub fn request(&self) -> serde_json::Value {
        if let Some(task) = &self.task {
            return serde_json::json!({"id":self.id,"method":"lab","documentId":self.draft,"text":self.text,"task":task,"reduction":self.reduction});
        }
        serde_json::json!({"id":self.id,"method":"suggest","documentId":self.draft,"text":self.text,"selected":self.text.get(self.range.clone()).unwrap_or(""),"instruction":self.instruction})
    }
}

impl Default for Library {
    fn default() -> Self {
        let mut draft = Draft::new("A little room to think");
        draft.text = "Good writing needs a little room. Room to try a thought, turn it over, and find the words that feel like your own.\n\nSometimes the first sentence is only a way into the second. Keep it nearby. You might come back to it.\n\nThis is a place for the almost-right words, the surprising detours, and the ideas you aren't ready to let go of.\n\nTake your time. There is more than one way to say it.".into();
        let start = draft.text.find("a little room").unwrap();
        draft.add_alternative(
            start..start + "a little room".len(),
            "space to breathe".into(),
        );
        draft.add_alternative(
            start..start + "a little room".len(),
            "a quiet corner".into(),
        );
        draft.stash.push(
            "A draft is a conversation with yourself. Leave a little space for an answer.".into(),
        );
        Self {
            writing_font: crate::typography::WritingFont::Newsreader,
            design_revision: DESIGN_REVISION,
            text_scale: 1.,
            page_width: Default::default(),
            recent_files: vec![],
            margin_open: false,
            margin_model: None,
            margin_pause_ms: DEFAULT_MARGIN_PAUSE_MS,
            version: 1,
            active: 0,
            drafts: vec![draft],
            pending: None,
        }
    }
}

pub const DEFAULT_MARGIN_PAUSE_MS: u32 = 1800;
fn default_margin_pause() -> u32 {
    DEFAULT_MARGIN_PAUSE_MS
}

fn unit_scale() -> f32 {
    1.
}

pub const MIN_SCALE: f32 = 0.7;
pub const MAX_SCALE: f32 = 1.8;

/// Next zoom step in tenths, clamped to the supported range.
pub fn step_scale(scale: f32, steps: i32) -> f32 {
    ((scale * 10.).round() + steps as f32).clamp(MIN_SCALE * 10., MAX_SCALE * 10.) / 10.
}

const RECENT_FILES: usize = 10;

/// Revision 1 introduced the Newsreader house style.
const DESIGN_REVISION: u32 = 1;

impl Library {
    /// Switch an older library to the current house style once; later font choices stick.
    pub fn adopt_design(&mut self) {
        if self.design_revision < DESIGN_REVISION {
            self.writing_font = crate::typography::WritingFont::Newsreader;
            self.design_revision = DESIGN_REVISION;
        }
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let mut library: Self =
            serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if library.version != 1
            || library.drafts.is_empty()
            || library.active >= library.drafts.len()
        {
            return Err("The saved library has an unsupported format".into());
        }
        library.adopt_design();
        library.drafts.iter_mut().for_each(Draft::retire_lab_versions);
        if library.recent_files.is_empty() {
            // Seed from drafts already linked to files, newest first.
            let linked: Vec<_> = library
                .drafts
                .iter()
                .rev()
                .filter_map(|d| d.source_file.as_ref().map(|f| f.path.clone()))
                .collect();
            for path in linked.into_iter().rev() {
                library.remember_file(path);
            }
        }
        Ok(library)
    }
    /// Put `path` first in the recent files list, keeping at most ten distinct entries.
    pub fn remember_file(&mut self, path: std::path::PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(RECENT_FILES);
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let temporary = path.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        use std::io::Write;
        let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
        file.write_all(&data)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        std::fs::rename(temporary, path).map_err(|e| e.to_string())
    }
    pub fn draft(&self) -> &Draft {
        &self.drafts[self.active]
    }
    pub fn draft_mut(&mut self) -> &mut Draft {
        &mut self.drafts[self.active]
    }
}

impl Draft {
    pub fn new(title: &str) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            title: title.into(),
            text: String::new(),
            alternatives: vec![],
            dimmed: vec![],
            stash: vec![],
            source_file: None,
            lab_marks: vec![],
            lab_hidden: vec![],
            lab_checked: vec![],
            lab_versions: vec![],
            lab_active: 0,
        }
    }
    pub fn add_alternative(&mut self, range: Range<usize>, choice: String) {
        if range.is_empty() || self.text.get(range.clone()).is_none() || choice.trim().is_empty() {
            return;
        }
        if let Some(group) = self
            .alternatives
            .iter_mut()
            .find(|a| !a.detached && a.range == range)
        {
            if choice != group.current && !group.choices.contains(&choice) {
                group.choices.push(choice);
            }
        } else {
            self.alternatives.push(Alternative {
                id: Uuid::new_v4().to_string(),
                current: self.text[range.clone()].into(),
                range,
                choices: vec![choice],
                detached: false,
                active: 0,
            });
        }
    }
    pub fn replace(&mut self, range: Range<usize>, value: &str) -> bool {
        if self.text.get(range.clone()).is_none() {
            return false;
        }
        let mut text = self.text.clone();
        text.replace_range(range, value);
        self.edit(text);
        true
    }
    pub fn choose(&mut self, id: &str, index: usize) -> bool {
        let Some(group) = self
            .alternatives
            .iter()
            .find(|a| a.id == id && !a.detached)
            .cloned()
        else {
            return false;
        };
        let Some(choice) = group.choices.get(index).cloned() else {
            return false;
        };
        if self.text.get(group.range.clone()) != Some(group.current.as_str()) {
            return false;
        }
        self.replace(group.range.clone(), &choice);
        let active = self.alternatives.iter_mut().find(|a| a.id == id).unwrap();
        active.range = group.range.start..group.range.start + choice.len();
        let previous_slot = group.active.min(group.choices.len());
        let target_slot = if index < previous_slot {
            index
        } else {
            index + 1
        };
        let mut ordered = group.choices;
        ordered.insert(previous_slot, group.current);
        ordered.remove(target_slot);
        active.current = choice;
        active.choices = ordered;
        active.active = target_slot;
        active.detached = false;
        true
    }
    /// Keep the wording now in the text and forget the other takes for this passage.
    pub fn settle(&mut self, id: &str) -> bool {
        let before = self.alternatives.len();
        self.alternatives.retain(|a| a.id != id || a.detached);
        self.alternatives.len() != before
    }
    pub fn alternative_at(&self, cursor: usize) -> Option<&Alternative> {
        self.alternatives
            .iter()
            .filter(|a| {
                !a.detached
                    && !a.choices.is_empty()
                    && a.range.contains(&cursor)
                    && self.text.get(a.range.clone()) == Some(a.current.as_str())
            })
            .min_by_key(|a| a.range.len())
    }
    /// Cycle the stable ordered alternatives, preserving the caret's character offset.
    pub fn cycle_at(&mut self, cursor: usize, forward: bool) -> Option<usize> {
        let group = self.alternative_at(cursor)?.clone();
        let character = self.text.get(group.range.start..cursor)?.chars().count();
        let count = group.choices.len() + 1;
        let current = group.active.min(count - 1);
        let next = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        let index = if next < current { next } else { next - 1 };
        if !self.choose(&group.id, index) {
            return None;
        }
        let group = self.alternatives.iter().find(|a| a.id == group.id)?;
        let character = character.min(group.current.chars().count().saturating_sub(1));
        Some(
            group.range.start
                + group
                    .current
                    .char_indices()
                    .nth(character)
                    .map(|(i, _)| i)
                    .unwrap_or(0),
        )
    }
    // Keep edits within a variant in that slot; crossing edits detach it for recovery.
    pub fn edit(&mut self, text: String) {
        if text == self.text {
            return;
        }
        let mut start = self
            .text
            .bytes()
            .zip(text.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !self.text.is_char_boundary(start) || !text.is_char_boundary(start) {
            start -= 1;
        }
        let mut suffix = self.text[start..]
            .bytes()
            .rev()
            .zip(text[start..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !self.text.is_char_boundary(self.text.len() - suffix)
            || !text.is_char_boundary(text.len() - suffix)
        {
            suffix -= 1;
        }
        let old_end = self.text.len() - suffix;
        let delta = text.len() as isize - self.text.len() as isize;
        let inserted = &text[start..text.len() - suffix];
        let continuation = start == old_end
            && !inserted.is_empty()
            && inserted
                .chars()
                .all(|c| c.is_alphanumeric() || "_-'".contains(c));
        let adjust = |r: &mut Range<usize>| -> bool {
            if r.end <= start && !(continuation && r.end == start) {
                true
            } else if r.start >= old_end && !(continuation && r.start == start) {
                r.start = r.start.saturating_add_signed(delta);
                r.end = r.end.saturating_add_signed(delta);
                true
            } else if start >= r.start && old_end <= r.end {
                r.end = r.end.saturating_add_signed(delta);
                r.end > r.start && text.get(r.clone()).is_some()
            } else {
                false
            }
        };
        for a in &mut self.alternatives {
            if !a.detached {
                if adjust(&mut a.range) {
                    if let Some(current) = text.get(a.range.clone()).filter(|s| !s.is_empty()) {
                        a.current = current.into();
                    } else {
                        a.detached = true;
                    }
                } else {
                    a.detached = true;
                }
            }
        }
        self.dimmed.retain_mut(|range| {
            adjust(range) && range.end > range.start && text.get(range.clone()).is_some()
        });
        self.lab_marks.retain_mut(|mark| {
            adjust(&mut mark.range) && text.get(mark.range.clone()) == Some(mark.quote.as_str())
        });
        self.lab_checked
            .retain(|kind| self.lab_marks.iter().any(|m| &m.kind == kind));
        self.lab_hidden.retain(|kind| {
            self.lab_checked.contains(kind) || self.lab_marks.iter().any(|m| &m.kind == kind)
        });
        self.text = text;
    }

    /// Earlier builds kept trimmed versions beside the draft. Keep the text on screen and
    /// set every other saved version aside in Overflow so no wording is lost.
    pub fn retire_lab_versions(&mut self) {
        for version in std::mem::take(&mut self.lab_versions) {
            if version.reduction != self.lab_active
                && version.text != self.text
                && !self.stash.contains(&version.text)
            {
                self.stash.push(version.text);
            }
        }
        self.lab_active = 0;
    }

    /// Empty Overflow: set-aside passages and alternatives whose passage was removed.
    pub fn clear_overflow(&mut self) -> bool {
        let before = self.stash.len() + self.alternatives.len();
        self.stash.clear();
        self.alternatives.retain(|a| !a.detached);
        before != self.stash.len() + self.alternatives.len()
    }

    pub fn has_lab_check(&self, kind: &str) -> bool {
        self.lab_checked.iter().any(|k| k == kind) || self.lab_marks.iter().any(|m| m.kind == kind)
    }
    pub fn lab_check_visible(&self, kind: &str) -> bool {
        self.has_lab_check(kind) && !self.lab_hidden.iter().any(|k| k == kind)
    }
    pub fn toggle_lab_check(&mut self, kind: &str) -> bool {
        if !self.has_lab_check(kind) {
            return false;
        }
        if self.lab_hidden.iter().any(|k| k == kind) {
            self.lab_hidden.retain(|k| k != kind);
        } else {
            self.lab_hidden.push(kind.into());
        }
        true
    }
    pub fn remove_lab_check(&mut self, kind: &str) {
        self.lab_marks.retain(|m| m.kind != kind);
        self.lab_checked.retain(|k| k != kind);
        self.lab_hidden.retain(|k| k != kind);
    }
    pub fn clear_lab_marks(&mut self) {
        self.lab_marks.clear();
        self.lab_checked.clear();
        self.lab_hidden.clear();
    }
    pub fn remove_lab_marks_at(&mut self, range: Range<usize>) -> usize {
        let previous = self.lab_marks.len();
        let mut affected = Vec::new();
        self.lab_marks.retain(|m| {
            let keep = if range.is_empty() {
                !m.range.contains(&range.start)
            } else {
                m.range.end <= range.start || m.range.start >= range.end
            };
            if !keep {
                affected.push(m.kind.clone());
            }
            keep
        });
        self.lab_checked.retain(|kind| {
            !affected.contains(kind) || self.lab_marks.iter().any(|m| &m.kind == kind)
        });
        self.lab_hidden.retain(|kind| {
            !affected.contains(kind)
                || self.lab_checked.contains(kind)
                || self.lab_marks.iter().any(|m| &m.kind == kind)
        });
        previous - self.lab_marks.len()
    }
}

pub fn byte_from_utf16(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, ch) in text.char_indices() {
        if units + ch.len_utf16() > offset {
            return index;
        }
        units += ch.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod lab_tests {
    use super::*;

    #[test]
    fn cached_check_visibility_is_independent_and_survives_reload() {
        let mut draft = Draft::new("Test");
        draft.text = "A vague sentence. A long sentence.".into();
        draft.lab_marks.push(LabMark {
            range: 0..17,
            quote: "A vague sentence.".into(),
            reason: "Vague.".into(),
            kind: "weak".into(),
        });
        draft.lab_checked = vec!["weak".into(), "long".into()];
        assert!(draft.toggle_lab_check("weak"));
        assert!(!draft.lab_check_visible("weak"));
        assert!(draft.lab_check_visible("long"));
        assert!(!draft.toggle_lab_check("tone"));
        assert_eq!(draft.lab_marks.len(), 1);
        let mut restored: Draft =
            serde_json::from_slice(&serde_json::to_vec(&draft).unwrap()).unwrap();
        assert!(restored.has_lab_check("weak"));
        assert!(!restored.lab_check_visible("weak"));
        assert!(restored.toggle_lab_check("weak"));
        assert!(restored.lab_check_visible("weak"));
        assert_eq!(restored.lab_marks.len(), 1);
        restored.remove_lab_check("weak");
        assert!(!restored.has_lab_check("weak"));
        assert!(restored.has_lab_check("long"));
    }

    #[test]
    fn removing_a_passage_highlight_preserves_other_checks_and_empty_cached_results() {
        let mut draft = Draft::new("Test");
        draft.text = "Café 🪴 is kind of clear. Another sentence.".into();
        let quote = "kind of";
        let start = draft.text.find(quote).unwrap();
        draft.lab_marks.push(LabMark {
            range: start..start + quote.len(),
            quote: quote.into(),
            reason: "A hedge.".into(),
            kind: "filler".into(),
        });
        let other = draft.text.find("Another sentence.").unwrap();
        draft.lab_marks.push(LabMark {
            range: other..draft.text.len(),
            quote: "Another sentence.".into(),
            reason: "Weak.".into(),
            kind: "weak".into(),
        });
        draft.lab_checked = vec!["filler".into(), "weak".into(), "tone".into()];
        draft.lab_hidden.push("weak".into());
        assert_eq!(draft.remove_lab_marks_at(start + 2..start + 2), 1);
        assert!(!draft.has_lab_check("filler"));
        assert!(!draft.lab_check_visible("weak"));
        assert!(draft.has_lab_check("tone"));
        assert_eq!(draft.remove_lab_marks_at(0..0), 0);
        assert!(draft.has_lab_check("tone"));
        draft.clear_lab_marks();
        assert!(
            draft.lab_marks.is_empty()
                && draft.lab_hidden.is_empty()
                && draft.lab_checked.is_empty()
        );
    }

    #[test]
    fn recent_files_move_to_front_without_duplicates_and_keep_ten() {
        let mut library = Library::default();
        for i in 0..12 {
            library.remember_file(format!("/tmp/{i}.md").into());
        }
        library.remember_file("/tmp/5.md".into());
        assert_eq!(library.recent_files.len(), 10);
        assert_eq!(library.recent_files[0], std::path::PathBuf::from("/tmp/5.md"));
        assert_eq!(library.recent_files[1], std::path::PathBuf::from("/tmp/11.md"));
        assert_eq!(library.recent_files.iter().filter(|p| p.ends_with("5.md")).count(), 1);
    }

    #[test]
    fn clearing_overflow_keeps_attached_alternatives() {
        let mut draft = Draft::new("Test");
        draft.text = "One two three.".into();
        draft.add_alternative(0..3, "Uno".into());
        draft.add_alternative(4..7, "Dos".into());
        draft.alternatives[1].detached = true;
        draft.stash.push("Set aside.".into());
        assert!(draft.clear_overflow());
        assert!(draft.stash.is_empty());
        assert_eq!(draft.alternatives.len(), 1);
        assert!(!draft.alternatives[0].detached);
        assert!(!draft.clear_overflow());
    }

    #[test]
    fn legacy_trim_versions_move_to_overflow_and_are_not_saved_again() {
        let legacy = serde_json::json!({"id":"d","title":"T","text":"A café needs room.","alternatives":[],"dimmed":[],"stash":[],
            "lab_active":10,"lab_versions":[
                {"reduction":0,"text":"A café needs a little room.","alternatives":[],"dimmed":[],"marks":[]},
                {"reduction":10,"text":"A café needs room.","alternatives":[],"dimmed":[],"marks":[]}]});
        let mut draft: Draft = serde_json::from_value(legacy).unwrap();
        draft.retire_lab_versions();
        assert_eq!(draft.text, "A café needs room.");
        assert_eq!(draft.stash, vec!["A café needs a little room."]);
        let saved = serde_json::to_value(&draft).unwrap();
        assert!(saved.get("lab_versions").is_none() && saved.get("lab_active").is_none());
    }

    #[test]
    fn lab_marks_shift_with_unicode_edits_and_drop_when_the_quote_changes() {
        let mut draft = Draft::new("Test");
        draft.text = "Café kind of helps.".into();
        draft.lab_marks.push(LabMark {
            range: 6..13,
            quote: "kind of".into(),
            reason: "A hedge.".into(),
            kind: "filler".into(),
        });
        draft.edit(format!("🪴 {}", draft.text));
        assert_eq!(draft.lab_marks[0].range, 11..18);
        let range = draft.lab_marks[0].range.clone();
        draft.replace(range, "sometimes");
        assert!(draft.lab_marks.is_empty());
    }

    #[test]
    fn existing_drafts_and_pending_suggestions_remain_compatible() {
        let old = serde_json::json!({"id":"draft-1","title":"Old","text":"A thought.","alternatives":[],"dimmed":[],"stash":[]});
        let draft: Draft = serde_json::from_value(old).unwrap();
        assert!(draft.lab_marks.is_empty() && draft.lab_versions.is_empty());
        let pending: Pending = serde_json::from_value(serde_json::json!({"id":"request-1","draft":"draft-1","text":"A thought.","range":{"start":2,"end":9},"instruction":""})).unwrap();
        assert_eq!(pending.request()["method"], "suggest");
        assert!(pending.task.is_none());
    }
}

/// The selection itself, or the word around a bare caret.
pub fn passage_range(text: &str, selection: Range<usize>) -> Range<usize> {
    if !selection.is_empty() {
        return selection;
    }
    let cursor = selection.start.min(text.len());
    if !text.is_char_boundary(cursor) {
        return 0..0;
    }
    let separator = char::is_whitespace;
    let start = text[..cursor]
        .char_indices()
        .rev()
        .find(|(_, c)| separator(*c))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    let end = text[cursor..]
        .char_indices()
        .find(|(_, c)| separator(*c))
        .map(|(i, _)| cursor + i)
        .unwrap_or(text.len());
    // Leave surrounding punctuation in place: "there." targets `there`.
    let edge = |c: char| {
        c.is_whitespace() || (c.is_ascii_punctuation() && c != '-') || "“”‘’«»…—–".contains(c)
    };
    let segment = &text[start..end];
    let trimmed = segment.trim_matches(edge);
    if trimmed.is_empty() {
        let plain = segment.trim();
        let leading = segment.len() - segment.trim_start().len();
        return start + leading..start + leading + plain.len();
    }
    let leading = segment.len() - segment.trim_start_matches(edge).len();
    start + leading..start + leading + trimmed.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeping_a_take_leaves_its_text_and_drops_the_group() {
        let mut d = Draft::new("Test");
        d.text = "The moon is there.".into();
        let start = d.text.find("there").unwrap();
        d.add_alternative(start..start + 5, "over there".into());
        let id = d.alternatives[0].id.clone();
        assert!(d.choose(&id, 0));
        assert!(d.settle(&id));
        assert_eq!(d.text, "The moon is over there.");
        assert!(d.alternatives.is_empty());
        assert!(!d.settle(&id));
    }
    #[test]
    fn text_zoom_steps_in_tenths_within_bounds_and_defaults_for_old_libraries() {
        assert_eq!(step_scale(1., 1), 1.1);
        assert_eq!(step_scale(1.1, -2), 0.9);
        assert_eq!(step_scale(MAX_SCALE, 3), MAX_SCALE);
        assert_eq!(step_scale(MIN_SCALE, -1), MIN_SCALE);
        let mut value = serde_json::to_value(Library::default()).unwrap();
        value.as_object_mut().unwrap().remove("text_scale");
        let library: Library = serde_json::from_value(value).unwrap();
        assert_eq!(library.text_scale, 1.);
    }
    #[test]
    fn arrows_cycle_the_full_ring_in_both_directions() {
        let mut d = Draft::new("Test");
        d.text = "A calm day".into();
        d.add_alternative(2..6, "quiet".into());
        d.add_alternative(2..6, "lovely".into());
        let mut caret = 3;
        for expected in ["A quiet day", "A lovely day", "A calm day"] {
            caret = d.cycle_at(caret, true).unwrap();
            assert_eq!(d.text, expected);
            assert_eq!(caret, 3);
        }
        for expected in ["A lovely day", "A quiet day", "A calm day"] {
            caret = d.cycle_at(caret, false).unwrap();
            assert_eq!(d.text, expected);
        }
        assert!(d.cycle_at(0, true).is_none());
        assert!(d.cycle_at(6, true).is_none());
    }
    #[test]
    fn cycling_keeps_unicode_carets_inside_shorter_variants() {
        let mut d = Draft::new("Test");
        d.text = "Try café.".into();
        d.add_alternative(4..9, "🪴".into());
        let caret = d.cycle_at(7, true).unwrap();
        assert_eq!(d.text, "Try 🪴.");
        assert_eq!(caret, 4);
        assert!(d.text.is_char_boundary(caret));
        assert_eq!(d.cycle_at(caret, false), Some(4));
        assert_eq!(d.text, "Try café.");
    }
    #[test]
    fn variants_swap_and_follow_edits() {
        let mut d = Draft::new("Test");
        d.text = "A quiet day.".into();
        d.add_alternative(2..7, "lovely".into());
        let id = d.alternatives[0].id.clone();
        assert!(d.choose(&id, 0));
        assert_eq!(d.text, "A lovely day.");
        assert!(d.choose(&id, 0));
        assert_eq!(d.text, "A quiet day.");
        d.edit("What a quiet day.".into());
        assert_eq!(d.alternatives[0].range, 7..12);
        d.edit("What a noisy day.".into());
        assert!(!d.alternatives[0].detached);
        assert_eq!(d.alternatives[0].current, "noisy");
        d.edit("What a day.".into());
        assert!(d.alternatives[0].detached);
        assert!(!d.choose(&id, 0));
    }
    #[test]
    fn unicode_offsets_and_anchors() {
        assert_eq!(byte_from_utf16("a🪴é", 3), 5);
        let mut d = Draft::new("Test");
        d.text = "café calm".into();
        d.add_alternative(6..10, "still".into());
        d.edit("cafè calm".into());
        assert_eq!(d.alternatives[0].range, 6..10);
        assert!(!d.alternatives[0].detached);
    }
    #[test]
    fn a_bare_caret_takes_its_word_and_a_selection_is_kept_exactly() {
        let text = "One short thought. A second sentence.\n\nA different paragraph.";
        let caret = text.find("short").unwrap() + 2;
        assert_eq!(&text[passage_range(text, caret..caret)], "short");
        let end = text.find("A different").unwrap();
        assert_eq!(&text[passage_range(text, end..end)], "A");
        assert_eq!(passage_range(text, 4..18), 4..18);
        assert_eq!(passage_range("", 0..0), 0..0);
        let caret = text.find("thought").unwrap() + 3;
        assert_eq!(&text[passage_range(text, caret..caret)], "thought");
        let quoted = "He said “there,” twice.";
        let caret = quoted.find("there").unwrap() + 1;
        assert_eq!(&quoted[passage_range(quoted, caret..caret)], "there");
        assert_eq!(&"well-made"[passage_range("well-made", 2..2)], "well-made");
    }
    #[test]
    fn dim_ranges_do_not_leak_to_other_words() {
        let mut d = Draft::new("Test");
        d.text = "one two".into();
        d.dimmed.push(4..7);
        d.edit("zero one two".into());
        assert_eq!(d.dimmed, vec![9..12]);
        d.edit("zero one three".into());
        assert_eq!(d.dimmed, vec![9..14]);
        d.edit("zero four".into());
        assert!(d.dimmed.is_empty());
    }
    #[test]
    fn editing_a_variant_keeps_its_alternatives_and_slot() {
        let mut d = Draft::new("Test");
        d.text = "A quiet day.".into();
        d.add_alternative(2..7, "calm".into());
        d.edit("A quietly day.".into());
        assert_eq!(d.alternatives[0].current, "quietly");
        assert_eq!(d.alternatives[0].range, 2..9);
        let caret = d.cycle_at(3, true).unwrap();
        assert_eq!(d.text, "A calm day.");
        d.edit("A calmer day.".into());
        assert_eq!(d.alternatives[0].active, 1);
        assert_eq!(d.alternatives[0].current, "calmer");
        d.cycle_at(caret, false);
        assert_eq!(d.text, "A quietly day.");
        d.edit("A very quietly day.".into());
        assert_eq!(d.alternatives[0].range, 7..14);
    }
    #[test]
    fn arbitrary_unicode_edits_leave_only_valid_attached_ranges() {
        let text = "A café 🪴 day.\nAnother thought.";
        let boundaries: Vec<_> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        for &start in &boundaries {
            for &end in boundaries.iter().filter(|&&end| end >= start) {
                for replacement in ["", "x", "é🪴 "] {
                    let mut draft = Draft::new("Test");
                    draft.text = text.into();
                    for phrase in ["café", "🪴", "Another thought"] {
                        let i = text.find(phrase).unwrap();
                        draft.add_alternative(i..i + phrase.len(), "another version".into());
                    }
                    draft.dimmed.push(2..text.len());
                    let mut edited = text.to_string();
                    edited.replace_range(start..end, replacement);
                    draft.edit(edited.clone());
                    assert_eq!(draft.text, edited);
                    for group in &draft.alternatives {
                        assert_eq!(group.choices, vec!["another version"]);
                        if !group.detached {
                            assert!(!group.current.is_empty());
                            assert_eq!(
                                draft.text.get(group.range.clone()),
                                Some(group.current.as_str())
                            );
                        }
                    }
                    for range in &draft.dimmed {
                        assert!(range.end > range.start);
                        assert!(draft.text.get(range.clone()).is_some());
                    }
                }
            }
        }
    }
}
