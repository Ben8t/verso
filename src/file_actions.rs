use crate::*;

impl Verso {
    pub(crate) fn import_file(
        &mut self,
        _: &ImportFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a text or Markdown file".into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            let path = match paths.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let Some(path) = path else {
                return;
            };
            let _ = view.update_in(cx, |this, window, cx| this.open_path(path, window, cx));
        })
        .detach();
    }

    /// Open a file into a draft, reusing the draft already linked to it.
    pub(crate) fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let requested = path.clone();
        cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { files::open(&path) })
                .await;
            let _ = view.update_in(cx, |this, window, cx| match result {
                Ok(draft) => {
                    let path = draft.source_file.as_ref().unwrap().path.clone();
                    if let Some(index) = this
                        .library
                        .drafts
                        .iter()
                        .position(|d| d.source_file.as_ref().is_some_and(|f| f.path == path))
                    {
                        this.library.active = index;
                    } else {
                        this.checkpoint();
                        this.library.drafts.push(draft);
                        this.library.active = this.library.drafts.len() - 1;
                    }
                    this.remember_file(path, cx);
                    this.reading = false;
                    this.context_open = false;
                    this.drafts_open = false;
                    this.sync_editor(window, cx);
                    this.editor.update(cx, |input, cx| input.focus(window, cx));
                    this.status = "File opened. ⌘S saves back to the same file.".into();
                    cx.notify();
                }
                Err(error) => {
                    // A recent file that has moved or been deleted leaves the menu.
                    if this.library.recent_files.contains(&requested) {
                        this.library.recent_files.retain(|p| p != &requested);
                        this.persist();
                        cx.set_menus(app_menus(&this.library.recent_files));
                    }
                    this.status = format!("Could not open file: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn remember_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.library.remember_file(path);
        self.persist();
        cx.set_menus(app_menus(&self.library.recent_files));
    }

    pub(crate) fn open_recent(
        &mut self,
        action: &OpenRecent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.library.recent_files.get(action.index).cloned() {
            self.open_path(path, window, cx);
        }
    }

    pub(crate) fn clear_recent(&mut self, _: &ClearRecent, _: &mut Window, cx: &mut Context<Self>) {
        self.library.recent_files.clear();
        self.persist();
        cx.set_menus(app_menus(&[]));
    }

    pub(crate) fn save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        self.persist();
        if self.saving_file {
            return;
        }
        if self.library.draft().source_file.is_none() {
            self.save_file_as(&SaveAs, window, cx);
            return;
        }
        self.saving_file = true;
        let draft = self.library.draft().clone();
        let id = draft.id.clone();
        self.status = "Saving file…".into();
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { files::save(&draft) })
                .await;
            let _ = view.update_in(cx, |this, _, cx| this.finish_file_save(&id, result, cx));
        })
        .detach();
    }

    pub(crate) fn save_file_as(&mut self, _: &SaveAs, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving_file {
            return;
        }
        self.persist();
        self.saving_file = true;
        let draft = self.library.draft().clone();
        let id = draft.id.clone();
        let directory = draft
            .source_file
            .as_ref()
            .and_then(|f| f.path.parent())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join("Documents"));
        let name = draft
            .source_file
            .as_ref()
            .map(|f| f.name())
            .unwrap_or_else(|| Self::markdown_filename(&draft.title));
        let paths = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |view, cx| {
            let path = match paths.await {
                Ok(Ok(Some(path))) => path,
                _ => {
                    let _ = view.update(cx, |this, cx| {
                        this.saving_file = false;
                        cx.notify();
                    });
                    return;
                }
            };
            let duplicate = view
                .update(cx, |this, _| {
                    let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                    this.library.drafts.iter().any(|d| {
                        d.id != id && d.source_file.as_ref().is_some_and(|f| f.path == path)
                    })
                })
                .unwrap_or(false);
            if duplicate {
                let _ = view.update(cx, |this, cx| {
                    this.saving_file = false;
                    this.status =
                        "That file is open in another draft. Choose a different name.".into();
                    cx.notify();
                });
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move { files::save_as(&draft, &path) })
                .await;
            let _ = view.update_in(cx, |this, _, cx| this.finish_file_save(&id, result, cx));
        })
        .detach();
    }

    fn finish_file_save(
        &mut self,
        id: &str,
        result: Result<files::SourceFile, String>,
        cx: &mut Context<Self>,
    ) {
        self.saving_file = false;
        match result {
            Ok(source) => {
                let name = source.name();
                let path = source.path.clone();
                if let Some(draft) = self.library.drafts.iter_mut().find(|d| d.id == id) {
                    draft.source_file = Some(source);
                }
                self.remember_file(path, cx);
                if !self.save_error {
                    self.status = format!("Saved {name}");
                }
            }
            Err(error) => self.status = format!("Could not save: {error}"),
        }
        cx.notify();
    }

    fn markdown_filename(title: &str) -> String {
        let name: String = title
            .chars()
            .map(|c| {
                if "/:\\".contains(c) || c.is_control() {
                    '-'
                } else {
                    c
                }
            })
            .collect();
        format!(
            "{}.md",
            if name.trim().is_empty() {
                "Untitled"
            } else {
                &name
            }
        )
    }

    pub(crate) fn export_file(
        &mut self,
        _: &ExportFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = self.library.draft().clone();
        let directory = PathBuf::from(std::env::var_os("HOME").unwrap()).join("Documents");
        let paths =
            cx.prompt_for_new_path(&directory, Some(&Self::markdown_filename(&draft.title)));
        cx.spawn_in(window, async move |view, cx| {
            let path = match paths.await {
                Ok(Ok(Some(path))) => path,
                _ => return,
            };
            let result = cx
                .background_executor()
                .spawn(async move { files::export_markdown(&draft, &path) })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.status = match result {
                    Ok(()) => "Markdown file exported".into(),
                    Err(e) => format!("Could not export: {e}"),
                };
                cx.notify();
            });
        })
        .detach();
    }
}
