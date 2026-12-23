//! Local files page: music folders on this PC, scanned and played without Spotify.

use crate::ui::*;

impl App {
    pub(crate) fn set_local(&mut self, tracks: Vec<Track>) {
        self.local_loaded = true;
        self.local_scanning = false;
        self.colls.insert(
            "local".into(),
            Collection {
                key: "local".into(),
                title: "Local files".into(),
                total: tracks.len() as u32,
                tracks: tracks.clone(),
                complete: true,
                ..Default::default()
            },
        );
        self.local = tracks;
    }

    /// Folders searched for local music.
    pub(crate) fn local_dirs(&self) -> Vec<String> {
        self.side.local_dirs.clone().unwrap_or_else(crate::local::default_dirs)
    }

    pub(crate) fn scan_local(&mut self) {
        self.local_scanning = true;
        self.be.send(Cmd::LocalScan(self.local_dirs()));
    }

    /// Starts the folder picker on its own thread (the dialog is modal).
    pub(crate) fn pick_folder(&mut self) {
        if self.folder_pick.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(rfd::FileDialog::new().set_title("Add a music folder").pick_folder());
        });
        self.folder_pick = Some(rx);
    }

    pub(crate) fn poll_folder_pick(&mut self) {
        let Some(rx) = &self.folder_pick else { return };
        match rx.try_recv() {
            Ok(Some(dir)) => {
                self.folder_pick = None;
                let d = dir.display().to_string();
                let mut dirs = self.local_dirs();
                if !dirs.iter().any(|x| x.eq_ignore_ascii_case(&d)) {
                    dirs.push(d);
                    self.side.local_dirs = Some(dirs);
                    self.side.save();
                    self.scan_local();
                }
            }
            Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.folder_pick = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    pub(crate) fn remove_folder(&mut self, d: &str) {
        let dirs: Vec<String> = self.local_dirs().into_iter().filter(|x| x != d).collect();
        self.side.local_dirs = Some(dirs);
        self.side.save();
        self.scan_local();
    }

    /// Music files on this PC: folders to look in, and everything found there.
    pub(crate) fn page_local(&mut self, ui: &mut Ui) {
        self.poll_folder_pick();
        let dirs = self.local_dirs();
        let tracks = self.local.clone();
        ui.add_space(6.0);
        overline(ui, ui.cursor().min, "ON THIS PC");
        ui.add_space(24.0);
        ui.label(egui::RichText::new("Local files").font(heavy(40.0)).color(TEXT));
        let dur: u64 = tracks.iter().map(|t| t.duration_ms).sum();
        let mut meta = if !self.local_loaded {
            "Looking for music…".to_owned()
        } else {
            format!("{} song{}", tracks.len(), if tracks.len() == 1 { "" } else { "s" })
        };
        if dur > 0 {
            meta.push_str(&format!(", {}", model::fmt_total(dur)));
        }
        meta.push_str(&format!("  ·  {} folder{}", dirs.len(), if dirs.len() == 1 { "" } else { "s" }));
        if self.local_scanning && self.local_loaded {
            meta.push_str("  ·  Rescanning…");
        }
        ui.label(egui::RichText::new(meta).font(semi(14.0)).color(DIM));
        ui.add_space(20.0);

        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        self.hero_buttons(ui, row.min, "local", &tracks, "Play");
        let mut x = row.left() + 124.0 + 34.0 + 22.0 + 20.0;
        let picking = self.folder_pick.is_some();
        if soft_btn(
            ui,
            &mut x,
            row.center().y,
            ic::ADD,
            if picking { "Choose a folder…" } else { "Add folder" },
            "local-add",
        )
        .clicked()
        {
            self.pick_folder();
        }
        if soft_btn(ui, &mut x, row.center().y, ic::SYNC, "Rescan", "local-rescan").clicked() && !self.local_scanning {
            self.scan_local();
        }
        if self.folder_pick.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        ui.add_space(18.0);

        // Folders, each opening in the file manager; the cross stops looking there.
        small_label(ui, "FOLDERS");
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if dirs.is_empty() {
                ui.label(egui::RichText::new("No folders yet. Add one to see its music here.").color(DIMMER));
            }
            for d in &dirs {
                let name =
                    Path::new(d).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| d.clone());
                let g = ui.painter().layout_no_wrap(name, semi(13.0), TEXT);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 74.0, 34.0), Sense::hover());
                let open = ui
                    .interact(
                        Rect::from_min_max(r.min, pos2(r.right() - 30.0, r.bottom())),
                        Id::unique(("dir", d)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("{d}\nClick to open the folder"));
                let x_r = Rect::from_center_size(pos2(r.right() - 17.0, r.center().y), vec2(24.0, 24.0));
                let xresp = ui
                    .interact(x_r, Id::unique(("dir-x", d)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Stop looking in this folder (files stay on disk)");
                ui.painter().rect_filled(r, 17, if open.hovered() || xresp.hovered() { HOVER } else { RAISED });
                ui.painter().text(
                    pos2(r.left() + 20.0, r.center().y),
                    Align2::CENTER_CENTER,
                    ic::FOLDER,
                    icon(13.0),
                    ACCENT_HOT,
                );
                ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, TEXT);
                if xresp.hovered() {
                    ui.painter().circle_filled(x_r.center(), 11.0, ACTIVE);
                }
                ui.painter().text(
                    x_r.center(),
                    Align2::CENTER_CENTER,
                    ic::CLOSE,
                    icon(9.0),
                    if xresp.hovered() { TEXT } else { DIM },
                );
                if open.clicked() {
                    open_folder(std::path::Path::new(d));
                }
                if xresp.clicked() {
                    remove = Some(d.clone());
                }
            }
        });
        if let Some(d) = remove {
            self.remove_folder(&d);
        }
        ui.add_space(22.0);

        if self.local_loaded && tracks.is_empty() {
            ui.label(
                egui::RichText::new("No music found yet. Add a folder with MP3, FLAC, M4A, OGG or WAV files.")
                    .font(body(14.0))
                    .color(DIM),
            );
            return;
        }
        if !tracks.is_empty() {
            let w = ui.available_width().min(360.0);
            search_field(ui, &mut self.local_q, "Filter by title, artist or album", w, 34.0, false);
            ui.add_space(14.0);
        }
        let q = self.local_q.trim().to_lowercase();
        let shown: Vec<Track> = if q.is_empty() {
            tracks
        } else {
            tracks
                .into_iter()
                .filter(|t| {
                    t.name.to_lowercase().contains(&q)
                        || t.artist_line().to_lowercase().contains(&q)
                        || t.album.as_ref().is_some_and(|a| a.name.to_lowercase().contains(&q))
                })
                .collect()
        };
        if shown.is_empty() {
            if !q.is_empty() {
                ui.label(egui::RichText::new("Nothing matches.").color(DIMMER));
            }
            return;
        }
        Frame::new()
            .fill(PANEL)
            .corner_radius(R_PANEL)
            .inner_margin(Margin { left: 10, right: 10, top: 8, bottom: 10 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.track_list(
                    ui,
                    "local",
                    &shown,
                    ListOpts { album: true, art: true, header: true, numbers: true, edit: false },
                );
            });
    }
}

/// Opens the file manager at a folder.
pub(crate) fn open_folder(dir: &std::path::Path) {
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    if let Ok(mut child) = std::process::Command::new(program).arg(dir).spawn() {
        // Collect it when it ends, or Linux keeps a dead entry for it as long as Resona runs.
        std::thread::spawn(move || child.wait());
    }
}

/// Opens the file manager at the file (selected, on Windows).
pub(crate) fn show_in_folder(p: &std::path::Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(not(windows))]
    if let Some(dir) = p.parent() {
        open_folder(dir);
    }
}

/// Quiet rounded button with an icon, placed at `x` (advanced past it).
pub(crate) fn soft_btn(ui: &mut Ui, x: &mut f32, cy: f32, glyph: &str, label: &str, id: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), semi(13.5), TEXT);
    let r = Rect::from_min_size(pos2(*x, cy - 20.0), vec2(g.size().x + 52.0, 40.0));
    let resp = ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect_filled(r, 20, if resp.hovered() { HOVER } else { RAISED });
    ui.painter().text(pos2(r.left() + 22.0, cy), Align2::CENTER_CENTER, glyph, icon(12.0), ACCENT_HOT);
    ui.painter().galley(pos2(r.left() + 38.0, cy - g.size().y / 2.0), g, TEXT);
    *x = r.right() + 10.0;
    resp
}
