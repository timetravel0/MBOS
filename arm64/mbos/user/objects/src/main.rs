//! objects: the MBOS document explorer ("Documents" in the launcher).
//!
//! Lists the model documents the app's principal may read, creates new ones, shows a
//! document's revision history with a read-only view of any revision, restores an earlier
//! revision as a new one (after a confirmation), and opens a document in the Editor with a
//! object-scoped delegated client channel (`Request::DelegateObject`): both apps then edit the same
//! authoritative object, never a copy. Changes committed elsewhere arrive as notices and
//! refresh the view. It holds no document state of its own besides what it shows.
//!
//! Organizing never changes a document's identity or history: rename, move to a collection
//! (a label; the place list offers every collection in use), move to the Trash and put back
//! are attribute changes the service journals (`Request::Set`). Search asks the service
//! (`Request::Search`: name or current text, any case). Import makes a new document from a
//! UTF-8 text file; Export writes the current text to a file.
//!
//! Back Up (with the launcher's `backup` grant) copies the whole journal, every document
//! with its history, to `/data/home/Backups/MBOS-backup-DATE.mbos` after checking that it
//! replays completely. Restore Backup checks the chosen file the same way, asks for a
//! confirmation, backs up the current state first, then asks the service to replace the
//! journal: the service starts again from it, so Documents closes and is opened again.
//! The status bar shows how much of the journal's room is used.
//!
//! Details, under the text, shows the revision on view: its type (schema binding), its
//! fields, its links to other documents (live: the target's current revision; pinned: a
//! fixed one) and, as things are now, the documents that link to it ("Used by"). Double-
//! clicking a link or a user selects that document. All of it comes from the service
//! (`ReadProperties`, `Trace`), which shows only what this app may read.
//!
//! Keyboard: Ctrl+N new document name, Enter or Ctrl+O open in the Editor, Ctrl+R restore
//! the revision shown, Ctrl+F search, Ctrl+L places, F2 rename, Ctrl+M collection, Ctrl+D
//! Trash / Put Back, Ctrl+I import, Ctrl+E export, Ctrl+B back up, Ctrl+Shift+B restore a
//! backup (Tab and the arrows move through lists).

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use mbos_client::model::proto::{Entry, Reply, Request as Req, RevInfo};
use mbos_client::model::semantic::{Reference, Value};
use mbos_client::model::trace::Relation;
use mbos_client::model::store::{Field, valid_name};
use mbos_client::model::{Error as ModelError, MAX_JOURNAL, MAX_NAME, MAX_TEXT};
use mbos_client::{Client, Failure};
use vibe_app::dialogs::{DialogMsg, Dialogs, FileDialog, MessageBox};
use vibe_app::{Context, WindowOptions};
use vibe_rt::abi::signals;
use vibe_rt::process::Command;
use vibe_rt::{fs, println};
use vibe_ui::*;

vibe_rt::entry!(main);

#[derive(Clone, Debug)]
enum Msg {
    Pick(usize),
    Open(usize),
    OpenSelected,
    NewName,
    Create,
    PickRev(usize),
    Restore,
    Answer(Option<usize>),
    Service(u32),
    Dialog(DialogMsg),
    FocusName,
    Search,
    FocusSearch,
    Place(usize),
    FocusPlaces,
    Rename,
    FocusRename,
    Move,
    FocusMove,
    Trash,
    Import,
    Imported(Option<String>),
    Export,
    Exported(Option<String>),
    Backup,
    PickBackup,
    BackupPicked(Option<String>),
    RestoreAnswer(Option<usize>),
    RestoreAnyway(Option<usize>),
    Restored,
    FollowLink(usize),
}

/// Which documents the list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    All,
    In(String),
    Trash,
}

impl Place {
    fn holds(&self, e: &Entry) -> bool {
        match self {
            Place::All => !e.trashed,
            Place::In(c) => !e.trashed && e.collection == *c,
            Place::Trash => e.trashed,
        }
    }
    fn label(&self) -> String {
        match self {
            Place::All => "All documents".into(),
            Place::In(c) => c.clone(),
            Place::Trash => "Trash".into(),
        }
    }
}

impl From<DialogMsg> for Msg {
    fn from(m: DialogMsg) -> Msg {
        Msg::Dialog(m)
    }
}

struct Docs(Vec<(Entry, String)>);

impl ListModel for Docs {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn row<'a>(&'a self, i: usize, row: &mut Row<'a>) {
        let (e, rev) = &self.0[i];
        let icon = if e.trashed {
            Icon::Trash
        } else {
            Icon::FileText
        };
        row.icon(icon, Tone::Accent).cell(&e.name).cell(rev);
    }
}

/// Rows of the Details list; `Some(id)`: double-clicking selects that document.
struct Details(Vec<(Option<u64>, String)>);

impl ListModel for Details {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn row<'a>(&'a self, i: usize, row: &mut Row<'a>) {
        row.cell(&self.0[i].1);
    }
}

struct Revs(Vec<(RevInfo, String)>);

impl ListModel for Revs {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn row<'a>(&'a self, i: usize, row: &mut Row<'a>) {
        row.cell(&self.0[i].1);
    }
}

/// A short first line is the document's title ("# " of Markdown dropped), else the file name
/// without its extension.
fn import_name(path: &str, text: &str) -> String {
    let first = text
        .lines()
        .map(|l| l.trim_start_matches('#').trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if first.chars().count() <= 80 && valid_name(first) {
        return first.into();
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s).trim();
    String::from(if valid_name(stem) { stem } else { "Imported" })
}

fn describe(f: Failure) -> String {
    match f {
        Failure::Service(ModelError::Denied) => "Not allowed for this app".into(),
        Failure::Service(ModelError::Conflict) => {
            "Changed meanwhile by another app; try again".into()
        }
        Failure::Service(ModelError::Malformed) => "Not accepted (check the name)".into(),
        Failure::Service(ModelError::Unavailable) => "The document store is unavailable".into(),
        Failure::Service(ModelError::Exhausted) => {
            "The document store is full: no room for this change".into()
        }
        Failure::Service(e) => format!("{e:?}"),
        Failure::Transport(vibe_rt::Error::TIMED_OUT) => {
            "The document store did not answer in time".into()
        }
        // The service restarts by itself; this window's channel to it does not.
        Failure::Transport(_) => {
            "The document store restarted: close Documents and open it again".into()
        }
        Failure::Protocol => "Unexpected answer from the document store".into(),
    }
}

/// Where backups go and where Restore Backup looks first.
const BACKUPS: &str = "/data/home/Backups";

/// `bytes` as "1.2 MB" (MiB, as the limits are).
fn megabytes(bytes: u64) -> String {
    let tenths = (bytes * 10).div_ceil(1024 * 1024);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// A new file name in [`BACKUPS`]: `PREFIX-YYYY-MM-DD-HHMMSS.mbos` (UTC), never an existing
/// file's.
fn backup_path(prefix: &str) -> String {
    let stamp = vibe_rt::time::DateTime::now_utc()
        .map(|t| {
            format!(
                "-{:04}-{:02}-{:02}-{:02}{:02}{:02}",
                t.year, t.month, t.day, t.hour, t.minute, t.second
            )
        })
        .unwrap_or_default();
    let mut path = format!("{BACKUPS}/{prefix}{stamp}.mbos");
    let mut n = 2;
    while fs::exists(&path) {
        path = format!("{BACKUPS}/{prefix}{stamp}-{n}.mbos");
        n += 1;
    }
    path
}

struct Explorer {
    client: Option<Client>,
    dialogs: Dialogs<Msg>,
    list: WidgetId,
    name_field: WidgetId,
    title: WidgetId,
    meta: WidgetId,
    revs: WidgetId,
    preview: WidgetId,
    details: WidgetId,
    status: WidgetId,
    open_btn: WidgetId,
    restore_btn: WidgetId,
    search: WidgetId,
    places: WidgetId,
    rename: WidgetId,
    collection: WidgetId,
    trash_btn: WidgetId,
    export_btn: WidgetId,
    usage: WidgetId,
    /// The backup file the user picked to restore and the chain head it was checked to
    /// end at (what the service must find there too), until confirmed.
    restore_from: Option<(String, [u8; 32])>,
    /// Selected document and revision shown.
    id: Option<u64>,
    rev: u64,
    latest: u64,
    /// The places offered (All, every collection in use, Trash) and the one shown.
    place_list: Vec<Place>,
    place: Place,
    /// Whether the selected document is in the Trash.
    trashed: bool,
    /// Every readable document of the last listing (names for Details, places to follow).
    all: Vec<Entry>,
}

impl Explorer {
    fn new(ui: &mut Ui<Msg>, cx: &Context<Msg>) -> Explorer {
        let client = Client::from_startup();
        let mut e = Explorer {
            client,
            dialogs: Dialogs::new(),
            list: WidgetId::NONE,
            name_field: WidgetId::NONE,
            title: WidgetId::NONE,
            meta: WidgetId::NONE,
            revs: WidgetId::NONE,
            preview: WidgetId::NONE,
            details: WidgetId::NONE,
            status: WidgetId::NONE,
            open_btn: WidgetId::NONE,
            restore_btn: WidgetId::NONE,
            search: WidgetId::NONE,
            places: WidgetId::NONE,
            rename: WidgetId::NONE,
            collection: WidgetId::NONE,
            trash_btn: WidgetId::NONE,
            export_btn: WidgetId::NONE,
            usage: WidgetId::NONE,
            restore_from: None,
            id: None,
            rev: 0,
            latest: 0,
            place_list: alloc::vec![Place::All, Place::Trash],
            place: Place::All,
            trashed: false,
            all: Vec::new(),
        };
        ui.build(|b| {
            b.column().fill().children(|b| {
                b.row().fill().align_items(Align::Stretch).children(|b| {
                    b.column()
                        .width(280)
                        .style(PanelStyle::Sidebar)
                        .children(|b| {
                            b.row()
                                .insets(Insets::new(16, 12, 10, 8))
                                .align_items(Align::Center)
                                .children(|b| {
                                    b.heading("Documents").fill();
                                    b.icon_button(Icon::Upload)
                                        .on_click(Msg::Import)
                                        .tooltip("Import a text file (Ctrl+I)");
                                });
                            b.column()
                                .insets(Insets::new(12, 0, 12, 8))
                                .spacing(6)
                                .children(|b| {
                                    b.text_field("")
                                        .placeholder("Search names and text")
                                        .on_change(Msg::Search)
                                        .bind(&mut e.search);
                                    b.dropdown(&["All documents", "Trash"], 0)
                                        .on_select(Msg::Place)
                                        .bind(&mut e.places);
                                });
                            b.separator();
                            b.list(Docs(Vec::new()))
                                .fill()
                                .transparent()
                                .on_select(Msg::Pick)
                                .on_activate(Msg::Open)
                                .bind(&mut e.list);
                            b.separator();
                            b.row()
                                .insets(Insets::new(12, 8, 12, 10))
                                .spacing(6)
                                .children(|b| {
                                    b.text_field("")
                                        .placeholder("New document name")
                                        .fill()
                                        .on_change(Msg::NewName)
                                        .on_submit(Msg::Create)
                                        .bind(&mut e.name_field);
                                    b.icon_button(Icon::Plus)
                                        .on_click(Msg::Create)
                                        .tooltip("Create document");
                                });
                        });
                    b.column()
                        .fill()
                        .insets(Insets::new(20, 14, 20, 12))
                        .spacing(10)
                        .children(|b| {
                            b.row().spacing(8).children(|b| {
                                b.column().fill().spacing(2).children(|b| {
                                    b.title("No document selected").bind(&mut e.title);
                                    b.caption("Create a document or pick one on the left.")
                                        .bind(&mut e.meta);
                                });
                                b.icon_button(Icon::Download)
                                    .on_click(Msg::Export)
                                    .tooltip("Export to a text file (Ctrl+E)")
                                    .bind(&mut e.export_btn);
                                b.button("Move to Trash")
                                    .icon(Icon::Trash)
                                    .on_click(Msg::Trash)
                                    .bind(&mut e.trash_btn);
                                b.button("Open in Editor")
                                    .icon(Icon::Edit)
                                    .primary()
                                    .on_click(Msg::OpenSelected)
                                    .bind(&mut e.open_btn);
                            });
                            b.row().spacing(8).align_items(Align::Center).children(|b| {
                                b.label("Name").small().dim();
                                b.text_field("")
                                    .fill()
                                    .on_change(Msg::NewName)
                                    .on_submit(Msg::Rename)
                                    .bind(&mut e.rename);
                                b.label("Collection").small().dim();
                                b.text_field("")
                                    .placeholder("None")
                                    .width(180)
                                    .on_change(Msg::NewName)
                                    .on_submit(Msg::Move)
                                    .bind(&mut e.collection);
                            });
                            b.row()
                                .fill()
                                .spacing(12)
                                .align_items(Align::Stretch)
                                .children(|b| {
                                    b.column().width(220).spacing(6).children(|b| {
                                        b.label("History").small().dim();
                                        b.list(Revs(Vec::new()))
                                            .fill()
                                            .on_select(Msg::PickRev)
                                            .bind(&mut e.revs);
                                        b.button("Restore this revision")
                                            .icon(Icon::Refresh)
                                            .on_click(Msg::Restore)
                                            .bind(&mut e.restore_btn);
                                    });
                                    b.column().fill().spacing(6).children(|b| {
                                        b.label("Content").small().dim();
                                        b.text_area("").read_only(true).fill().bind(&mut e.preview);
                                        b.label("Details").small().dim();
                                        b.list(Details(Vec::new()))
                                            .height(170)
                                            .on_activate(Msg::FollowLink)
                                            .bind(&mut e.details);
                                    });
                                });
                        });
                });
                b.row()
                    .insets(Insets::new(16, 6, 16, 6))
                    .style(PanelStyle::StatusBar)
                    .children(|b| {
                        b.label("").small().dim().fill().bind(&mut e.status);
                        b.label("").small().dim().bind(&mut e.usage);
                        b.button("Back Up")
                            .on_click(Msg::Backup)
                            .tooltip("Copy every document with its history to Backups (Ctrl+B)");
                        b.button("Restore Backup…")
                            .on_click(Msg::PickBackup)
                            .tooltip("Replace all documents with a backup (Ctrl+Shift+B)");
                    });
            });
        });
        ui.on_key(|key, m, _| match key {
            Key::Char('n') if m.ctrl => Some(Msg::FocusName),
            Key::Char('o') if m.ctrl => Some(Msg::OpenSelected),
            Key::Char('r') if m.ctrl => Some(Msg::Restore),
            Key::Char('f') if m.ctrl => Some(Msg::FocusSearch),
            Key::Char('l') if m.ctrl => Some(Msg::FocusPlaces),
            Key::Char('m') if m.ctrl => Some(Msg::FocusMove),
            Key::Char('d') if m.ctrl => Some(Msg::Trash),
            Key::Char('i') if m.ctrl => Some(Msg::Import),
            Key::Char('e') if m.ctrl => Some(Msg::Export),
            Key::Char('b' | 'B') if m.ctrl && m.shift => Some(Msg::PickBackup),
            Key::Char('b') if m.ctrl => Some(Msg::Backup),
            Key::F(2) => Some(Msg::FocusRename),
            _ => None,
        });
        ui.focus(e.name_field);
        match &e.client {
            Some(c) => {
                // The closing is reported once: it stays asserted.
                let _ = cx.watch(c.handle(), signals::READABLE, Msg::Service);
                let _ = cx.watch_once(c.handle(), signals::PEER_CLOSED, Msg::Service);
            }
            None => e.say(
                ui,
                "This app was started without access to the document store.",
            ),
        }
        e.reload(ui, None);
        e
    }

    fn say(&self, ui: &mut Ui<Msg>, s: &str) {
        ui.set_text(self.status, s);
    }

    /// Shows how much of the journal's room is used; warns past 90 %.
    fn show_usage(&mut self, ui: &mut Ui<Msg>) {
        let Some(Ok((used, limit))) = self.client.as_mut().map(|c| c.usage()) else {
            return;
        };
        let text = format!("{} of {} used", megabytes(used), megabytes(limit));
        ui.set_text(self.usage, &text);
        if used * 10 > limit * 9 {
            self.say(ui, "The document store is almost full");
        }
    }

    /// Copies the whole journal, checked, to a new file in [`BACKUPS`]; returns its path.
    fn backup(&mut self, ui: &mut Ui<Msg>, prefix: &str) -> Option<String> {
        let bytes = match self.client.as_mut()?.backup() {
            Ok(b) => b,
            Err(f) => {
                self.say(ui, &format!("Back up failed: {}", describe(f)));
                return None;
            }
        };
        // What is written must be what Restore accepts: the same complete replay.
        let records = match mbos_client::model::journal::replay(&bytes) {
            Ok(r) if r.torn == 0 => r.records,
            _ => {
                self.say(ui, "Back up failed: the copy did not check out");
                return None;
            }
        };
        let path = backup_path(prefix);
        // Whole or not at all, and on the disk before it is reported.
        if let Err(e) = fs::write_atomic(&path, &bytes) {
            self.say(ui, &format!("Back up failed: cannot write {path} ({e:?})"));
            return None;
        }
        println!(
            "objects: backed up {} records ({} bytes) to {}",
            records,
            bytes.len(),
            path
        );
        self.say(ui, &format!("Backed up to {path}"));
        Some(path)
    }

    /// Checks the picked file, then asks before replacing everything with it.
    fn ask_restore_backup(&mut self, ui: &mut Ui<Msg>, path: String) {
        // Sized first: a file larger than any journal is never loaded.
        let check = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= MAX_JOURNAL)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|b| mbos_client::model::journal::replay(&b).ok())
            .filter(|r| r.torn == 0 && r.records > 0);
        let Some(r) = check else {
            println!("objects: {} is not a complete backup", path);
            self.restore_from = None;
            self.say(ui, "Not a complete MBOS backup: nothing was changed");
            return;
        };
        let text = format!(
            "All documents and their history are replaced by the backup's ({} documents). The current documents are backed up to {BACKUPS} first.",
            r.store.objects.len()
        );
        self.restore_from = Some((path, r.head));
        self.dialogs.message(
            ui,
            MessageBox::new("Restore this backup?", &text)
                .icon(Icon::Warning)
                .button("Restore")
                .cancel("Cancel"),
            Msg::RestoreAnswer,
        );
    }

    /// Backs up the current state, then restores; if that backup fails (a damaged journal,
    /// a full disk) asks again before restoring without it.
    fn restore_backup(&mut self, ui: &mut Ui<Msg>) {
        if self.backup(ui, "MBOS-before-restore").is_some() {
            return self.replace_with_backup(ui);
        }
        self.dialogs.message(
            ui,
            MessageBox::new(
                "Restore without a backup of the current documents?",
                "The current documents could not be backed up (see the status bar). If you restore now, they are replaced and cannot be got back.",
            )
            .icon(Icon::Warning)
            .button("Restore Anyway")
            .cancel("Cancel"),
            Msg::RestoreAnyway,
        );
    }

    fn replace_with_backup(&mut self, ui: &mut Ui<Msg>) {
        let Some((path, head)) = self.restore_from.take() else {
            return;
        };
        let req = Req::RestoreBackup {
            path: path.clone(),
            head,
        };
        let Some(Reply::Restored { records }) = self.call(ui, &req) else {
            return;
        };
        println!("objects: restored {} records from {}", records, path);
        self.dialogs.message(
            ui,
            MessageBox::new(
                "Backup restored",
                "The document store is starting again from the backup. Open Documents again from the launcher.",
            )
            .icon(Icon::Info)
            .button("Close Documents"),
            |_| Msg::Restored,
        );
    }

    fn call(&mut self, ui: &mut Ui<Msg>, req: &Req) -> Option<Reply> {
        let r = self.client.as_mut()?.call(req);
        match r {
            Ok(r) => Some(r),
            Err(f) => {
                self.say(ui, &describe(f));
                None
            }
        }
    }

    /// The whole text of revision `rev` (0: current) of `id`.
    fn read(&mut self, ui: &mut Ui<Msg>, id: u64, rev: u64) -> Option<String> {
        match self.client.as_mut()?.read(id, rev) {
            Ok(d) => Some(d.text),
            Err(f) => {
                self.say(ui, &describe(f));
                None
            }
        }
    }

    /// Re-reads the list (the place shown, filtered by the search), keeping (or moving to)
    /// `select`.
    fn reload(&mut self, ui: &mut Ui<Msg>, select: Option<u64>) {
        let Some(Reply::Listing(all)) = self.call(ui, &Req::List) else {
            return;
        };
        self.update_places(ui, &all);
        self.all = all.clone();
        self.show_usage(ui);
        let query = String::from(ui.text(self.search).trim());
        let found = if query.is_empty() {
            all
        } else {
            let Some(Reply::Listing(v)) = self.call(
                ui,
                &Req::Search {
                    query: query.clone(),
                },
            ) else {
                return;
            };
            println!("objects: search \"{}\": {} matches", query, v.len());
            v
        };
        let want = select.or(self.id);
        let rows: Vec<(Entry, String)> = found
            .into_iter()
            .filter(|e| self.place.holds(e))
            .map(|e| {
                let r = format!("rev {}", e.rev);
                (e, r)
            })
            .collect();
        // The document asked for, else the first one (nothing selected only when empty).
        let pos = want
            .and_then(|id| rows.iter().position(|(e, _)| e.id == id))
            .or((!rows.is_empty()).then_some(0));
        let n = rows.len();
        let names: Vec<String> = rows
            .iter()
            .map(|(e, r)| format!("{} ({r})", e.name))
            .collect();
        println!("objects: {} documents: {}", n, names.join(", "));
        if let Some(l) = ui.list_model_mut::<Docs>(self.list) {
            l.0 = rows;
        }
        ui.list_rows_changed(self.list, 0..n);
        ui.set_selected(self.list, pos);
        match pos {
            Some(i) => self.show(ui, i, select.is_some()),
            None => self.clear(ui, n),
        }
    }

    /// Offers every collection in use; a place that no longer exists falls back to All.
    fn update_places(&mut self, ui: &mut Ui<Msg>, all: &[Entry]) {
        let mut names: Vec<&str> = all
            .iter()
            .filter(|e| !e.trashed && !e.collection.is_empty())
            .map(|e| e.collection.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let mut places = alloc::vec![Place::All];
        places.extend(names.iter().map(|c| Place::In(String::from(*c))));
        places.push(Place::Trash);
        if !places.contains(&self.place) {
            self.place = Place::All;
        }
        if places != self.place_list {
            let labels: Vec<String> = places.iter().map(Place::label).collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            ui.set_items(self.places, &refs);
            self.place_list = places;
        }
        let at = self.place_list.iter().position(|p| *p == self.place);
        ui.set_selected(self.places, at);
    }

    fn pick_place(&mut self, ui: &mut Ui<Msg>, i: usize) {
        let Some(p) = self.place_list.get(i).cloned() else {
            return;
        };
        println!("objects: showing {}", p.label());
        self.place = p;
        self.reload(ui, None);
    }

    /// Commits one attribute of the selected document.
    fn set(&mut self, ui: &mut Ui<Msg>, field: Field) -> bool {
        let Some(id) = self.id else { return false };
        let done = matches!(
            self.call(
                ui,
                &Req::Set {
                    id,
                    field: field.clone()
                }
            ),
            Some(Reply::Committed { .. })
        );
        if done {
            let (log, said) = match &field {
                Field::Name(n) => (
                    format!("renamed object {id} to \"{n}\""),
                    format!("Renamed to \u{201c}{n}\u{201d}"),
                ),
                Field::Collection(c) if c.is_empty() => (
                    format!("moved object {id} out of its collection"),
                    "Removed from its collection".into(),
                ),
                Field::Collection(c) => (
                    format!("moved object {id} to collection \"{c}\""),
                    format!("Moved to \u{201c}{c}\u{201d}"),
                ),
                Field::Trashed(true) => (
                    format!("object {id} moved to the trash"),
                    "Moved to the Trash: Put Back restores it".into(),
                ),
                Field::Trashed(false) => (format!("object {id} put back"), "Put back".into()),
            };
            println!("objects: {}", log);
            self.say(ui, &said);
            self.reload(ui, Some(id));
        }
        done
    }

    fn rename(&mut self, ui: &mut Ui<Msg>) {
        let name = String::from(ui.text(self.rename).trim());
        if name.is_empty() {
            self.say(ui, "A document needs a name.");
            return;
        }
        self.set(ui, Field::Name(name));
    }

    fn move_to(&mut self, ui: &mut Ui<Msg>) {
        let c = String::from(ui.text(self.collection).trim());
        self.set(ui, Field::Collection(c));
    }

    fn import(&mut self, ui: &mut Ui<Msg>, path: &str) {
        // Checked before reading, so a huge file is never loaded.
        let size = fs::metadata(path).map_or(0, |m| m.len());
        let big = size > MAX_TEXT as u64;
        let bytes = match if big { Ok(Vec::new()) } else { fs::read(path) } {
            Ok(b) => b,
            Err(e) => return self.say(ui, &format!("Cannot read {path} ({e:?})")),
        };
        let refused = if big || bytes.len() > MAX_TEXT {
            Some("Too large to import: documents hold up to 1 MiB of text.")
        } else if core::str::from_utf8(&bytes).is_err() {
            Some("Not a text file: only UTF-8 text can be imported.")
        } else {
            None
        };
        if let Some(why) = refused {
            println!(
                "objects: import of {} refused ({} bytes): {}",
                path,
                size.max(bytes.len() as u64),
                why
            );
            return self.say(ui, why);
        }
        let text = String::from_utf8(bytes).unwrap_or_default();
        let mut name = import_name(path, &text);
        while name.len() > MAX_NAME {
            name.pop();
        }
        let made = self.client.as_mut().map(|c| c.create(&name, &text));
        let id = match made {
            Some(Ok((id, _))) => id,
            Some(Err(f)) => return self.say(ui, &describe(f)),
            None => return,
        };
        println!("objects: imported {} as object {}", path, id);
        // The new document must be visible: no search hides it.
        ui.set_text(self.search, "");
        self.say(ui, &format!("Imported \u{201c}{name}\u{201d}"));
        if self.place == Place::Trash {
            self.place = Place::All;
        }
        if let Place::In(c) = self.place.clone() {
            self.id = Some(id);
            self.set(ui, Field::Collection(c));
        }
        self.reload(ui, Some(id));
    }

    fn export(&mut self, ui: &mut Ui<Msg>, path: &str) {
        let Some(id) = self.id else { return };
        let Some(text) = self.read(ui, id, 0) else {
            return;
        };
        match fs::write(path, text.as_bytes()) {
            Ok(()) => {
                println!(
                    "objects: exported object {} to {} ({} bytes)",
                    id,
                    path,
                    text.len()
                );
                self.say(ui, &format!("Exported to {path}"));
            }
            Err(e) => self.say(ui, &format!("Cannot write {path} ({e:?})")),
        }
    }

    fn clear(&mut self, ui: &mut Ui<Msg>, n: usize) {
        self.id = None;
        ui.set_text(self.title, "No document selected");
        ui.set_text(
            self.meta,
            &if n > 0 {
                format!("{n} documents")
            } else if !ui.text(self.search).trim().is_empty() {
                "Nothing matches the search.".into()
            } else if self.place == Place::Trash {
                "The Trash is empty.".into()
            } else {
                "No documents here yet: type a name on the left and press Enter.".into()
            },
        );
        ui.set_text(self.trash_btn, "Move to Trash");
        ui.set_text(self.preview, "");
        if let Some(l) = ui.list_model_mut::<Revs>(self.revs) {
            l.0.clear();
        }
        ui.list_rows_changed(self.revs, 0..0);
        self.set_details(ui, Vec::new());
        ui.set_text(self.rename, "");
        ui.set_text(self.collection, "");
        for w in [
            self.open_btn,
            self.restore_btn,
            self.trash_btn,
            self.export_btn,
            self.rename,
            self.collection,
        ] {
            ui.set_enabled(w, false);
        }
    }

    /// Shows document row `i`; `latest` jumps to its newest revision.
    fn show(&mut self, ui: &mut Ui<Msg>, i: usize, latest: bool) {
        let Some((id, name, collection, trashed)) = ui
            .list_model::<Docs>(self.list)
            .and_then(|l| l.0.get(i))
            .map(|(e, _)| (e.id, e.name.clone(), e.collection.clone(), e.trashed))
        else {
            return;
        };
        self.trashed = trashed;
        ui.set_text(self.rename, &name);
        ui.set_text(self.collection, &collection);
        ui.set_text(
            self.trash_btn,
            if trashed { "Put Back" } else { "Move to Trash" },
        );
        let same = self.id == Some(id);
        self.id = Some(id);
        let Some(Reply::History { revisions, .. }) = self.call(ui, &Req::History { id }) else {
            return;
        };
        self.latest = revisions.last().map_or(0, |r| r.rev);
        if !same || latest || self.rev == 0 || self.rev > self.latest {
            self.rev = self.latest;
        }
        let rows: Vec<(RevInfo, String)> = revisions
            .into_iter()
            .rev()
            .map(|r| {
                let mut s = format!("Revision {} \u{b7} {} bytes", r.rev, r.len);
                if r.restored_from != 0 {
                    s.push_str(&format!(" \u{b7} restored {}", r.restored_from));
                }
                (r, s)
            })
            .collect();
        let n = rows.len();
        let sel = rows.iter().position(|(r, _)| r.rev == self.rev);
        if let Some(l) = ui.list_model_mut::<Revs>(self.revs) {
            l.0 = rows;
        }
        ui.list_rows_changed(self.revs, 0..n);
        ui.set_selected(self.revs, sel);
        ui.set_text(self.title, &name);
        let mut meta = format!(
            "Object {id} \u{b7} {} revision{} \u{b7} current revision {}",
            self.latest,
            if self.latest == 1 { "" } else { "s" },
            self.latest
        );
        if !collection.is_empty() {
            meta.push_str(&format!(" \u{b7} in {collection}"));
        }
        if trashed {
            meta.push_str(" \u{b7} in the Trash");
        }
        ui.set_text(self.meta, &meta);
        self.show_rev(ui);
        for w in [
            self.open_btn,
            self.trash_btn,
            self.export_btn,
            self.rename,
            self.collection,
        ] {
            ui.set_enabled(w, true);
        }
    }

    fn show_rev(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.id else { return };
        if let Some(text) = self.read(ui, id, self.rev) {
            ui.set_text(self.preview, &text);
            println!(
                "objects: showing object {} revision {} of {} ({} bytes)",
                id,
                self.rev,
                self.latest,
                text.len()
            );
        }
        ui.set_enabled(self.restore_btn, self.rev != self.latest);
        self.show_details(ui, id, self.rev);
    }

    fn name_of(&self, id: u64) -> String {
        self.all
            .iter()
            .find(|e| e.id == id)
            .map_or_else(|| format!("Object {id}"), |e| e.name.clone())
    }

    /// Type, fields and links of revision `rev` of `id`, and what links to `id` now.
    fn show_details(&mut self, ui: &mut Ui<Msg>, id: u64, rev: u64) {
        let rows = match self.detail_rows(id, rev) {
            Ok(rows) => rows,
            Err(Failure::Service(ModelError::Exhausted)) => {
                alloc::vec![(None, String::from("Too many links to show"))]
            }
            Err(f) => {
                self.say(ui, &describe(f));
                alloc::vec![(None, String::from("Details unavailable"))]
            }
        };
        self.set_details(ui, rows);
    }

    fn detail_rows(&mut self, id: u64, rev: u64) -> Result<Vec<(Option<u64>, String)>, Failure> {
        let c = self.client.as_mut().ok_or(Failure::Protocol)?;
        let (rev, properties, binding) = c.properties(id, rev)?;
        let out = c.trace(Reference { id, revision: rev }, false)?;
        let used = c.trace(Reference { id, revision: 0 }, true)?;
        let mut rows = Vec::new();
        if let Some(b) = binding {
            rows.push((Some(b.id), format!("Type: {} (revision {})", self.name_of(b.id), b.revision)));
        }
        let fields: Vec<String> = properties
            .iter()
            .filter_map(|(k, v)| match v {
                Value::Text(t) => Some(format!("Field  {k} = \"{t}\"")),
                Value::Integer(n) => Some(format!("Field  {k} = {n}")),
                Value::Boolean(b) => Some(format!("Field  {k} = {}", if *b { "yes" } else { "no" })),
                Value::Reference(_) => None,
            })
            .collect();
        let nfields = fields.len();
        if fields.is_empty() {
            rows.push((None, String::from("No fields")));
        }
        rows.extend(fields.into_iter().map(|f| (None, f)));
        let links: Vec<(Option<u64>, String)> = out
            .iter()
            .filter_map(|e| match &e.relation {
                Relation::Property(k) => Some((
                    Some(e.target.id),
                    if e.target.revision == 0 {
                        format!("Link  {k} -> {} (live, now rev. {})", self.name_of(e.target.id), e.resolved_revision)
                    } else {
                        format!("Link  {k} -> {} (pinned, rev. {})", self.name_of(e.target.id), e.target.revision)
                    },
                )),
                _ => None,
            })
            .collect();
        let nlinks = links.len();
        if links.is_empty() {
            rows.push((None, String::from("No links")));
        }
        rows.extend(links);
        let users: Vec<(Option<u64>, String)> = used
            .iter()
            .filter(|e| e.source.id != id)
            .filter_map(|e| match &e.relation {
                Relation::Property(k) => Some((
                    Some(e.source.id),
                    format!(
                        "Used by  {} \u{b7} {k} ({})",
                        self.name_of(e.source.id),
                        if e.target.revision == 0 { "live" } else { "pinned" }
                    ),
                )),
                Relation::Schema => Some((Some(e.source.id), format!("Used by  {} \u{b7} type", self.name_of(e.source.id)))),
                Relation::RestoredFrom => None,
            })
            .collect();
        let nusers = users.len();
        if users.is_empty() {
            rows.push((None, String::from("Not used by other documents")));
        }
        rows.extend(users);
        println!(
            "objects: details object {} revision {}: {} fields, {} links, used by {}",
            id, rev, nfields, nlinks, nusers
        );
        Ok(rows)
    }

    fn set_details(&mut self, ui: &mut Ui<Msg>, rows: Vec<(Option<u64>, String)>) {
        let n = rows.len();
        if let Some(l) = ui.list_model_mut::<Details>(self.details) {
            l.0 = rows;
        }
        ui.list_rows_changed(self.details, 0..n);
        ui.set_selected(self.details, None);
    }

    /// Selects the document a Details row names, switching to a place that shows it.
    fn follow(&mut self, ui: &mut Ui<Msg>, i: usize) {
        let Some(id) = ui
            .list_model::<Details>(self.details)
            .and_then(|l| l.0.get(i))
            .and_then(|(id, _)| *id)
        else {
            return;
        };
        let Some(e) = self.all.iter().find(|e| e.id == id) else {
            return;
        };
        if !self.place.holds(e) {
            self.place = if e.trashed { Place::Trash } else { Place::All };
        }
        ui.set_text(self.search, "");
        println!("objects: followed link to object {}", id);
        self.reload(ui, Some(id));
    }

    fn create(&mut self, ui: &mut Ui<Msg>) {
        let name = String::from(ui.text(self.name_field).trim());
        if name.is_empty() {
            self.say(ui, "Type a name for the new document first.");
            ui.focus(self.name_field);
            return;
        }
        if let Some(Reply::Committed { id, .. }) = self.call(
            ui,
            &Req::Create {
                name: name.clone(),
                text: String::new(),
            },
        ) {
            println!("objects: created object {} \"{}\"", id, name);
            ui.set_text(self.name_field, "");
            self.say(ui, &format!("Created \u{201c}{name}\u{201d}"));
            self.reload(ui, Some(id));
            self.open(ui);
        }
    }

    fn open(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.id else { return };
        let h = match self.client.as_mut().map(|c| c.delegate_object(id,true)) {
            Some(Ok(h)) => h,
            Some(Err(f)) => return self.say(ui, &describe(f)),
            None => return,
        };
        match Command::new("/bin/editor")
            .arg("--object")
            .arg(&format!("{id}"))
            .handle(h)
            .spawn()
        {
            Ok(p) => {
                println!(
                    "objects: opened object {} in the editor (pid {})",
                    id,
                    p.pid()
                );
                self.say(ui, "Opened in the Editor");
            }
            Err(e) => self.say(ui, &format!("Cannot start the Editor ({e:?})")),
        }
    }

    fn ask_restore(&mut self, ui: &mut Ui<Msg>) {
        if self.id.is_none() || self.rev == self.latest {
            return;
        }
        let text = format!(
            "Revision {} becomes the current text as a new revision {}. Nothing is deleted: every revision stays in the history.",
            self.rev,
            self.latest + 1
        );
        self.dialogs.message(
            ui,
            MessageBox::new("Restore this revision?", &text)
                .icon(Icon::Refresh)
                .button("Restore")
                .cancel("Cancel"),
            Msg::Answer,
        );
    }

    fn restore(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.id else { return };
        let (base, rev) = (self.latest, self.rev);
        if let Some(Reply::Committed { rev: new, .. }) =
            self.call(ui, &Req::Restore { id, base, rev })
        {
            println!(
                "objects: restored object {} revision {} as {}",
                id, rev, new
            );
            self.say(ui, &format!("Restored revision {rev} as revision {new}"));
            self.reload(ui, Some(id));
        }
    }

    fn service(&mut self, ui: &mut Ui<Msg>, observed: u32) {
        if observed & signals::PEER_CLOSED != 0 {
            // The service restarts by itself (init); this window's channel to it does not.
            println!("objects: the document store went away");
            self.say(
                ui,
                "The document store restarted: close Documents and open it again",
            );
            return;
        }
        let changes = self
            .client
            .as_mut()
            .map(|c| c.take_changes())
            .unwrap_or_default();
        if let Some((id, rev)) = changes.last() {
            println!("objects: object {} now at revision {}", id, rev);
            // Showing the newest revision: follow to the new one; else keep the one shown.
            let follow = self.id.filter(|_| self.rev == self.latest);
            self.reload(ui, follow);
        }
    }
}

impl App for Explorer {
    type Msg = Msg;
    fn update(&mut self, ui: &mut Ui<Msg>, msg: Msg) {
        match msg {
            Msg::Dialog(m) => self.dialogs.update(ui, m),
            Msg::Pick(i) => self.show(ui, i, true),
            Msg::Open(i) => {
                self.show(ui, i, true);
                self.open(ui);
            }
            Msg::OpenSelected => self.open(ui),
            Msg::NewName => {}
            Msg::Create => self.create(ui),
            Msg::PickRev(i) => {
                if let Some(r) = ui
                    .list_model::<Revs>(self.revs)
                    .and_then(|l| l.0.get(i))
                    .map(|(r, _)| r.rev)
                {
                    self.rev = r;
                    self.show_rev(ui);
                }
            }
            Msg::Restore => self.ask_restore(ui),
            Msg::Answer(Some(0)) => self.restore(ui),
            Msg::Answer(_) => {}
            Msg::Service(o) => self.service(ui, o),
            Msg::FocusName => ui.focus(self.name_field),
            Msg::Search => self.reload(ui, None),
            Msg::FocusSearch => ui.focus(self.search),
            Msg::Place(i) => self.pick_place(ui, i),
            Msg::FocusPlaces => ui.focus(self.places),
            Msg::Rename => self.rename(ui),
            Msg::FocusRename if self.id.is_some() => ui.focus(self.rename),
            Msg::Move => self.move_to(ui),
            Msg::FocusMove if self.id.is_some() => ui.focus(self.collection),
            Msg::FocusRename | Msg::FocusMove => {}
            Msg::Trash => {
                if self.id.is_some() {
                    self.set(ui, Field::Trashed(!self.trashed));
                }
            }
            Msg::Import => self.dialogs.file(
                ui,
                FileDialog::open()
                    .title("Import a Text File")
                    .filter("Text", &["txt", "md"]),
                Msg::Imported,
            ),
            Msg::Imported(Some(p)) => self.import(ui, &p),
            Msg::Export => {
                if self.id.is_some() {
                    let name = String::from(ui.text(self.rename).trim());
                    self.dialogs.file(
                        ui,
                        FileDialog::save(&format!("{name}.txt"))
                            .title("Export Document")
                            .filter("Text", &["txt"]),
                        Msg::Exported,
                    );
                }
            }
            Msg::Exported(Some(p)) => self.export(ui, &p),
            Msg::Imported(None) | Msg::Exported(None) => {}
            Msg::Backup => {
                self.backup(ui, "MBOS-backup");
            }
            Msg::PickBackup => self.dialogs.file(
                ui,
                FileDialog::open()
                    .title("Restore a Backup")
                    .dir(BACKUPS)
                    .filter("MBOS backup", &["mbos"]),
                Msg::BackupPicked,
            ),
            Msg::BackupPicked(Some(p)) => self.ask_restore_backup(ui, p),
            Msg::RestoreAnswer(Some(0)) => self.restore_backup(ui),
            Msg::RestoreAnyway(Some(0)) => self.replace_with_backup(ui),
            Msg::Restored => ui.close(),
            Msg::FollowLink(i) => self.follow(ui, i),
            Msg::BackupPicked(None) | Msg::RestoreAnswer(_) | Msg::RestoreAnyway(_) => {
                self.restore_from = None
            }
        }
    }
}

fn main() -> i32 {
    vibe_app::run(
        WindowOptions::new("Documents", 940, 600)
            .min_size(640, 420)
            .app("Documents", Icon::FileText),
        Explorer::new,
    )
}
