//! `cargo xtask e2e --only mbos` (MBOS patch): the first vertical slice of the model
//! service, through the real desktop with injected mouse and keyboard, two boots on one
//! scratch disk (`target/e2e/mbos.img`, recreated every run). Screenshots
//! `target/e2e/mbos-*.png`, serial logs `target/e2e/serial-mbos-*.log`.
//!
//! Boot 1: desktop → Documents (Object Explorer) from the launcher → create "Meeting
//! notes" → it opens in the Editor (A) → type, save (revision 2; the explorer follows the
//! change notice) → a second Editor (B) on the same object from the explorer, over a
//! delegated channel → both edit; B saves (revision 3); A had unsaved changes, so it is
//! told, and its save is refused as stale → an editor started from a terminal (no model
//! capability) cannot open the object.
//! Boot 2: the explorer lists the document at revision 3 with its history; revision 2 is
//! shown and restored (confirmation) as revision 4, which the Editor opens.
//! Host: the journal on the image replays (the guest's own `mbos-model` code) to exactly
//! those revisions, each by the desktop principal.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::e2e::{Image, Report, shot};
use crate::screenshot::{Session, SessionOpts};

const T: Duration = Duration::from_secs(30);
const NAME: &str = "Meeting notes";
const A_TEXT: &str = "Agenda: review the model service";
const B_TEXT: &str = " and decide the next slice";
const A_LATE: &str = " (draft from A)";

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

#[derive(Clone, Copy, Debug)]
struct R {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl R {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[derive(Debug)]
struct Win {
    id: String,
    title: String,
    frame: R,
    content: R,
}

fn rect(pos: &str, size: &str) -> Option<R> {
    let (x, y) = pos.split_once(',')?;
    let (w, h) = size.split_once('x')?;
    Some(R {
        x: x.parse().ok()?,
        y: y.parse().ok()?,
        w: w.parse().ok()?,
        h: h.parse().ok()?,
    })
}

/// The window list of the newest `wmlog` report, topmost last as the compositor prints it.
fn windows(s: &Session) -> Vec<Win> {
    let log = s.serial_lines();
    let Some(start) = log.iter().rposition(|l| l.contains("compositor: windows ")) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for l in &log[start + 1..] {
        let Some(rest) = l.split("compositor: window ").nth(1) else {
            continue;
        };
        let Some((id, rest)) = rest.split_once(' ') else {
            continue;
        };
        let Some((title, geo)) = rest.rsplit_once("\" frame ") else {
            continue;
        };
        let f: Vec<&str> = geo.split_whitespace().collect();
        let (Some(frame), Some(content)) = (
            f.first().zip(f.get(1)).and_then(|(p, s)| rect(p, s)),
            f.get(3).zip(f.get(4)).and_then(|(p, s)| rect(p, s)),
        ) else {
            continue;
        };
        v.push(Win {
            id: id.into(),
            title: title.trim_start_matches('"').into(),
            frame,
            content,
        });
    }
    v
}

fn find(s: &Session, id: &str) -> Result<Win, String> {
    windows(s)
        .into_iter()
        .find(|w| w.id == id)
        .ok_or_else(|| format!("window {id} not in the list"))
}

/// Waits for a new window whose title contains `title` (not one of `known`).
fn new_window(s: &mut Session, title: &str, known: &[&str]) -> Result<Win, String> {
    for _ in 0..40 {
        sleep(500);
        if let Some(w) = windows(s)
            .into_iter()
            .find(|w| w.title.contains(title) && !known.contains(&w.id.as_str()))
        {
            sleep(400);
            return find(s, &w.id);
        }
    }
    Err(format!("no new \"{title}\" window"))
}

fn click(s: &mut Session, x: i32, y: i32) -> Result<(), String> {
    s.move_to(x.max(0) as u32, y.max(0) as u32)?;
    sleep(40);
    s.button("left", true)?;
    sleep(30);
    s.button("left", false)?;
    sleep(300);
    Ok(())
}

/// Points of window `w` that no window above it covers (the compositor lists windows bottom
/// to top), away from the resize borders: its title bar first (a click there only focuses
/// and raises), then its content.
fn uncovered(all: &[Win], w: &Win) -> Vec<(i32, i32)> {
    let (f, c) = (w.frame, w.content);
    let above: Vec<&Win> = all.iter().skip_while(|o| o.id != w.id).skip(1).collect();
    let title = (f.y + 10..c.y - 8)
        .step_by(6)
        .flat_map(|y| (f.x + 60..f.x + f.w - 150).step_by(12).map(move |x| (x, y)));
    let body = (c.y + 40..c.y + c.h - 24)
        .step_by(8)
        .flat_map(|y| (c.x + 24..c.x + c.w - 24).step_by(8).map(move |x| (x, y)));
    title
        .chain(body)
        // Resize handles reach a few pixels outside a frame: keep clear of them too.
        .filter(|&(x, y)| {
            !above.iter().any(|o| {
                let f = o.frame;
                R {
                    x: f.x - 16,
                    y: f.y - 16,
                    w: f.w + 32,
                    h: f.h + 32,
                }
                .contains(x, y)
            })
        })
        .collect()
}

/// Drags window `id` (the topmost, just opened) by its title bar so its frame starts at
/// `(x, y)`, then waits for the new geometry.
fn drag_to(s: &mut Session, id: &str, x: i32, y: i32) -> Result<Win, String> {
    let w = find(s, id)?;
    let grab = (w.frame.x + 120, w.frame.y + (w.content.y - w.frame.y) / 2);
    let (dx, dy) = (x - w.frame.x, y - w.frame.y);
    s.move_to(grab.0 as u32, grab.1 as u32)?;
    sleep(60);
    s.button("left", true)?;
    for i in 1..=10 {
        sleep(30);
        s.move_to(
            (grab.0 + dx * i / 10).max(0) as u32,
            (grab.1 + dy * i / 10).max(0) as u32,
        )?;
    }
    sleep(60);
    s.button("left", false)?;
    for _ in 0..20 {
        sleep(300);
        let w = find(s, id)?;
        if (w.frame.x, w.frame.y) == (x, y) {
            return Ok(w);
        }
    }
    Err(format!("window {id} did not move to {x},{y}"))
}

/// Focuses window `id` with a click where nothing covers it; checks the compositor says so.
fn focus(s: &mut Session, id: &str) -> Result<(), String> {
    for _ in 0..3 {
        let all = windows(s);
        let w = all.iter().find(|w| w.id == id).ok_or("window gone")?;
        let &(x, y) = uncovered(&all, w)
            .first()
            .ok_or_else(|| format!("window {id} is covered"))?;
        click(s, x, y)?;
        for _ in 0..10 {
            sleep(300);
            if focused(s).as_deref() == Some(id) {
                return Ok(());
            }
        }
    }
    Err(format!("window {id} did not take the focus"))
}

/// The focused window of the newest `wmlog` report.
fn focused(s: &Session) -> Option<String> {
    let log = s.serial_lines();
    let start = log
        .iter()
        .rposition(|l| l.contains("compositor: windows "))?;
    log[start + 1..]
        .iter()
        .filter(|l| l.contains("compositor: window "))
        .find(|l| l.contains(" focused"))
        .and_then(|l| {
            l.split("compositor: window ")
                .nth(1)?
                .split(' ')
                .next()
                .map(String::from)
        })
}

fn launch(s: &mut Session, query: &str) -> Result<(), String> {
    s.chord(&["meta_l"])?;
    sleep(500);
    s.type_text(query)?;
    sleep(300);
    s.chord(&["ret"])
}

/// A screenshot that is not blank: many distinct colours (a desktop, not a flat fill).
fn evidence(s: &mut Session, r: &mut Report, name: &str, out: &Path) -> Result<Image, String> {
    sleep(600);
    let img = shot(s, name, out)?;
    let mut seen = std::collections::HashSet::new();
    for y in (0..img.h).step_by(7) {
        for x in (0..img.w).step_by(7) {
            seen.insert(img.at(x, y));
        }
    }
    r.check(seen.len() > 40, || {
        format!("{name}: screen looks blank ({} colours)", seen.len())
    });
    Ok(img)
}

fn wait(s: &mut Session, r: &mut Report, text: &str) -> bool {
    let ok = s.wait_serial(text, T);
    r.check(ok.is_ok(), || {
        format!(
            "expected \"{text}\": {}",
            ok.as_ref().err().map_or("", |e| e.as_str())
        )
    });
    ok.is_ok()
}

/// Waits for every line of `texts`, in any order, printed after `mark`.
fn wait_all(s: &mut Session, r: &mut Report, mark: usize, texts: &[&str]) {
    for t in texts {
        s.rewind(mark);
        wait(s, r, t);
    }
}

fn disk(out: &Path) -> PathBuf {
    out.join("mbos.img")
}

fn boot(rest: &[String], quiet: bool, img: &Path) -> Result<Session, String> {
    let mut common = crate::parse(rest)?;
    common.disk = Some(img.display().to_string());
    common.timeout.get_or_insert(600);
    let mut append = String::from("wmlog swcursor");
    if !common.append.is_empty() {
        append.push(' ');
        append.push_str(&std::mem::take(&mut common.append));
    }
    Session::start(&SessionOpts {
        common,
        ready: "compositor: ready".into(),
        quiet,
        append,
    })
}

fn finish(s: Session, out: &Path, name: &str, bad: &mut usize) {
    let log = s.serial_lines();
    let _ = std::fs::write(
        out.join(format!("serial-mbos-{name}.log")),
        log.join("\n") + "\n",
    );
    s.quit();
    *bad += crate::e2e::bad_log_lines(&log);
}

fn first_boot(s: &mut Session, r: &mut Report, out: &Path) -> Result<(), String> {
    // modeld starts before the desktop: search the whole log.
    let ready = s.position();
    s.rewind(0);
    wait(s, r, "modeld: ready, 0 records");
    s.rewind(ready);
    evidence(s, r, "mbos-01-desktop", out)?;
    // 2. Object Explorer from the launcher.
    launch(s, "docu")?;
    wait(s, r, "objects: window shown");
    let ex = new_window(s, "Documents", &[])?;
    evidence(s, r, "mbos-02-explorer-empty", out)?;
    // 3-4. Create a document by name: it opens in the Editor.
    s.type_text(NAME)?;
    s.chord(&["ret"])?;
    wait(s, r, &format!("objects: created object 1 \"{NAME}\""));
    wait(
        s,
        r,
        &format!("editor: opened object 1 \"{NAME}\" at revision 1"),
    );
    let a = new_window(s, "Editor", &[&ex.id])?;
    // Side by side with the second editor later: each keeps an uncovered part to click.
    let a = drag_to(s, &a.id, 10, 40)?;
    // 5-6. Edit and save through the service.
    s.type_text(A_TEXT)?;
    let mark = s.position();
    s.chord(&["ctrl", "s"])?;
    // 9. The explorer follows (a change notice, no copy), in either order.
    wait_all(
        s,
        r,
        mark,
        &[
            "editor: saved object 1 as revision 2",
            "objects: object 1 now at revision 2",
            "objects: showing object 1 revision 2 of 2",
        ],
    );
    evidence(s, r, "mbos-03-saved-rev2", out)?;
    // 8. A second process on the same object: Editor B from the explorer.
    focus(s, &ex.id)?;
    s.chord(&["ctrl", "o"])?;
    wait(
        s,
        r,
        &format!("editor: opened object 1 \"{NAME}\" at revision 2"),
    );
    let b = new_window(s, "Editor", &[&ex.id, &a.id])?;
    let b = drag_to(s, &b.id, 1280 - b.frame.w - 10, 60)?;
    s.chord(&["ctrl", "end"])?;
    s.type_text(B_TEXT)?;
    // A starts its own change, then B saves first.
    focus(s, &a.id)?;
    s.chord(&["ctrl", "end"])?;
    s.type_text(A_LATE)?;
    focus(s, &b.id)?;
    let mark = s.position();
    s.chord(&["ctrl", "s"])?;
    wait_all(
        s,
        r,
        mark,
        &[
            "editor: saved object 1 as revision 3",
            "objects: object 1 now at revision 3",
        ],
    );
    sleep(800);
    evidence(s, r, "mbos-04-two-editors", out)?;
    // 10. A's save is stale: refused, nothing overwritten.
    focus(s, &a.id)?;
    s.chord(&["ctrl", "s"])?;
    wait(s, r, "editor: save of object 1 refused: stale revision 2");
    evidence(s, r, "mbos-05-stale-refused", out)?;
    s.chord(&["esc"])?;
    sleep(400);
    // 11. A process without the model capability: a terminal's editor.
    launch(s, "term")?;
    wait(s, r, "terminal: window shown");
    sleep(1500);
    s.type_text("editor --object 1")?;
    s.chord(&["ret"])?;
    wait(
        s,
        r,
        "editor: object 1 refused: no access to the document store",
    );
    evidence(s, r, "mbos-06-unauthorized", out)?;
    let log = s.serial_lines();
    r.check(
        !log.iter()
            .any(|l| l.contains("saved object 1 as revision 4")),
        || "an extra revision was saved".into(),
    );
    Ok(())
}

fn second_boot(s: &mut Session, r: &mut Report, out: &Path) -> Result<(), String> {
    // 12-13. After the reboot: the same document and history.
    let ready = s.position();
    s.rewind(0);
    wait(s, r, "modeld: ready, 3 records, 1 objects");
    s.rewind(ready);
    launch(s, "docu")?;
    wait(s, r, &format!("objects: 1 documents: {NAME} (rev 3)"));
    wait(s, r, "objects: showing object 1 revision 3 of 3");
    let ex = new_window(s, "Documents", &[])?;
    evidence(s, r, "mbos-07-after-reboot", out)?;
    // 14. Pick revision 2 in the history list (newest first: its second row) with the mouse,
    // then restore it from the keyboard (with a confirmation).
    let (cx, cy) = (ex.content.x, ex.content.y);
    click(s, cx + 400, cy + 93 + 48)?;
    wait(
        s,
        r,
        &format!(
            "objects: showing object 1 revision 2 of 3 ({} bytes)",
            A_TEXT.len()
        ),
    );
    s.chord(&["ctrl", "r"])?;
    sleep(800);
    evidence(s, r, "mbos-08-restore-confirm", out)?;
    s.chord(&["ret"])?;
    wait(s, r, "objects: restored object 1 revision 2 as 4");
    s.chord(&["ctrl", "o"])?;
    wait(
        s,
        r,
        &format!("editor: opened object 1 \"{NAME}\" at revision 4"),
    );
    sleep(1000);
    evidence(s, r, "mbos-09-restored", out)?;
    Ok(())
}

/// The journal on the image, replayed by the model's own code.
fn check_journal(img: &Path, r: &mut Report) -> Result<(), String> {
    let mut fs = vibe_fs::host::open_image(img, true)?;
    let bytes = fs
        .read_file("/.model/journal")
        .map_err(|e| format!("host read of the journal: {e:?}"))?;
    let rp = mbos_model::journal::replay(&bytes)
        .map_err(|c| format!("journal corrupt at {}", c.offset))?;
    r.check(rp.torn == 0 && rp.records == 4, || {
        format!("journal: {} records, {} torn bytes", rp.records, rp.torn)
    });
    let Some(o) = rp.store.get(1) else {
        r.check(false, || "journal: no object 1".into());
        return Ok(());
    };
    let b = format!("{A_TEXT}{B_TEXT}");
    let want: [(&str, u64); 4] = [("", 0), (A_TEXT, 0), (&b, 0), (A_TEXT, 2)];
    r.check(o.name == NAME && o.revisions.len() == want.len(), || {
        format!("journal: {:?} with {} revisions", o.name, o.revisions.len())
    });
    for (i, (rev, (text, from))) in o.revisions.iter().zip(want).enumerate() {
        r.check(
            rev.text == text && rev.restored_from == from && rev.principal == 1000,
            || {
                format!(
                    "journal revision {}: {:?} from {} by {}",
                    i + 1,
                    rev.text,
                    rev.restored_from,
                    rev.principal
                )
            },
        );
    }
    Ok(())
}

pub fn run(rest: &[String], quiet: bool, out: &Path) -> Result<(Report, usize), String> {
    let img = disk(out);
    let _ = std::fs::remove_file(&img);
    let fs = vibe_fs::host::create_image(&img, 32 << 20)?;
    fs.unmount().map_err(|e| e.to_string())?;
    let mut r = Report::default();
    let mut bad = 0;
    let mut s = boot(rest, quiet, &img)?;
    let res = first_boot(&mut s, &mut r, out);
    if res.is_err() {
        let _ = shot(&mut s, "mbos-failure-1", out);
    }
    finish(s, out, "1", &mut bad);
    res?;
    let mut s = boot(rest, quiet, &img)?;
    let res = second_boot(&mut s, &mut r, out);
    if res.is_err() {
        let _ = shot(&mut s, "mbos-failure-2", out);
    }
    finish(s, out, "2", &mut bad);
    res?;
    check_journal(&img, &mut r)?;
    Ok((r, bad))
}
