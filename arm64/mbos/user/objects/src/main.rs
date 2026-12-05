//! objects: the MBOS document explorer ("Documents" in the launcher).
//!
//! Lists the model documents the app's principal may read, creates new ones, shows a
//! document's revision history with a read-only view of any revision, restores an earlier
//! revision as a new one (after a confirmation), and opens a document in the Editor with a
//! delegated client channel (`Request::Delegate`): both apps then edit the same
//! authoritative object, never a copy. Changes committed elsewhere arrive as notices and
//! refresh the view. It holds no document state of its own besides what it shows.
//!
//! Keyboard: Ctrl+N new document name, Enter or Ctrl+O open in the Editor, Ctrl+Down /
//! Ctrl+Up older / newer revision, Ctrl+R restore the revision shown.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use mbos_client::model::Error as ModelError;
use mbos_client::model::proto::{Entry, Reply, Request as Req, RevInfo};
use mbos_client::{Client, Failure};
use vibe_app::dialogs::{DialogMsg, Dialogs, MessageBox};
use vibe_app::{Context, WindowOptions};
use vibe_rt::abi::signals;
use vibe_rt::println;
use vibe_rt::process::Command;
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
    /// Show the next older (+1) or newer (-1) revision.
    Step(i32),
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
        row.icon(Icon::FileText, Tone::Accent)
            .cell(&self.0[i].0.name)
            .cell(&self.0[i].1);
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

fn describe(f: Failure) -> String {
    match f {
        Failure::Service(ModelError::Denied) => "Not allowed for this app".into(),
        Failure::Service(ModelError::Conflict) => {
            "Changed meanwhile by another app; try again".into()
        }
        Failure::Service(ModelError::Malformed) => "Not accepted (check the name)".into(),
        Failure::Service(ModelError::Unavailable) => "The document store is unavailable".into(),
        Failure::Service(e) => format!("{e:?}"),
        Failure::Transport(e) => format!("Cannot reach the document store ({e:?})"),
        Failure::Protocol => "Unexpected answer from the document store".into(),
    }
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
    status: WidgetId,
    open_btn: WidgetId,
    restore_btn: WidgetId,
    /// Selected document and revision shown.
    id: Option<u64>,
    rev: u64,
    latest: u64,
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
            status: WidgetId::NONE,
            open_btn: WidgetId::NONE,
            restore_btn: WidgetId::NONE,
            id: None,
            rev: 0,
            latest: 0,
        };
        ui.build(|b| {
            b.column().fill().children(|b| {
                b.row().fill().align_items(Align::Stretch).children(|b| {
                    b.column()
                        .width(280)
                        .style(PanelStyle::Sidebar)
                        .children(|b| {
                            b.row().insets(Insets::new(16, 12, 10, 8)).children(|b| {
                                b.heading("Documents").fill();
                            });
                            b.row()
                                .insets(Insets::new(12, 0, 12, 8))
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
                            b.separator();
                            b.list(Docs(Vec::new()))
                                .fill()
                                .transparent()
                                .on_select(Msg::Pick)
                                .on_activate(Msg::Open)
                                .bind(&mut e.list);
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
                                b.button("Open in Editor")
                                    .icon(Icon::Edit)
                                    .primary()
                                    .on_click(Msg::OpenSelected)
                                    .bind(&mut e.open_btn);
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
                                    });
                                });
                        });
                });
                b.row()
                    .insets(Insets::new(16, 6, 16, 6))
                    .style(PanelStyle::StatusBar)
                    .children(|b| {
                        b.label("").small().dim().fill().bind(&mut e.status);
                    });
            });
        });
        ui.on_key(|key, m, _| match key {
            Key::Char('n') if m.ctrl => Some(Msg::FocusName),
            Key::Char('o') if m.ctrl => Some(Msg::OpenSelected),
            Key::Char('r') if m.ctrl => Some(Msg::Restore),
            Key::Down if m.ctrl => Some(Msg::Step(1)),
            Key::Up if m.ctrl => Some(Msg::Step(-1)),
            _ => None,
        });
        ui.focus(e.name_field);
        match &e.client {
            Some(c) => {
                let _ = cx.watch(
                    c.handle(),
                    signals::READABLE | signals::PEER_CLOSED,
                    Msg::Service,
                );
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

    /// Re-reads the list, keeping (or moving to) `select`.
    fn reload(&mut self, ui: &mut Ui<Msg>, select: Option<u64>) {
        let Some(Reply::Listing(v)) = self.call(ui, &Req::List) else {
            return;
        };
        let want = select.or(self.id);
        let rows: Vec<(Entry, String)> = v
            .into_iter()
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

    fn clear(&mut self, ui: &mut Ui<Msg>, n: usize) {
        self.id = None;
        ui.set_text(self.title, "No document selected");
        ui.set_text(
            self.meta,
            &if n == 0 {
                "No documents yet: type a name on the left and press Enter.".into()
            } else {
                format!("{n} documents")
            },
        );
        ui.set_text(self.preview, "");
        if let Some(l) = ui.list_model_mut::<Revs>(self.revs) {
            l.0.clear();
        }
        ui.list_rows_changed(self.revs, 0..0);
        ui.set_enabled(self.open_btn, false);
        ui.set_enabled(self.restore_btn, false);
    }

    /// Shows document row `i`; `latest` jumps to its newest revision.
    fn show(&mut self, ui: &mut Ui<Msg>, i: usize, latest: bool) {
        let Some((id, name)) = ui
            .list_model::<Docs>(self.list)
            .and_then(|l| l.0.get(i))
            .map(|(e, _)| (e.id, e.name.clone()))
        else {
            return;
        };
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
        ui.set_text(
            self.meta,
            &format!(
                "Object {id} \u{b7} {} revisions \u{b7} current revision {}",
                self.latest, self.latest
            ),
        );
        self.show_rev(ui);
        ui.set_enabled(self.open_btn, true);
    }

    fn show_rev(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.id else { return };
        if let Some(Reply::Document { text, .. }) = self.call(ui, &Req::Read { id, rev: self.rev })
        {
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
        let h = match self.client.as_mut().map(|c| c.delegate()) {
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
            self.say(ui, "The document store went away.");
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
            Msg::Step(d) => {
                let n = ui.list_model::<Revs>(self.revs).map_or(0, |l| l.0.len());
                let i = ui.selected(self.revs).map_or(0, |i| i as i64 + d as i64);
                if n > 0 && (0..n as i64).contains(&i) {
                    ui.set_selected(self.revs, Some(i as usize));
                    self.update(ui, Msg::PickRev(i as usize));
                }
            }
        }
    }
}

fn main() -> i32 {
    vibe_app::run(
        WindowOptions::new("Documents", 860, 560)
            .min_size(560, 360)
            .app("Documents", Icon::FileText),
        Explorer::new,
    )
}
