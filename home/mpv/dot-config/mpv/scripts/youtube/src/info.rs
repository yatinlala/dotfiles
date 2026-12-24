//! The description, collapsed at first, and the comments below it, as one list of selectable rows.
use crate::{
    draw::*,
    fetch::{self, Comment, Job, Video},
};
use anyhow::{Result, bail};
use cairo::Context;
use pangocairo::{
    FontMap,
    functions::show_layout,
    pango::{self, SCALE, prelude::*},
};
use smithay_client_toolkit::{
    reexports::calloop::channel::Sender,
    seat::keyboard::{Keysym as K, Modifiers},
};
use std::{
    collections::HashSet,
    ops::Range,
    process::{Command, Stdio},
};

/// The widest that text gets; it is centered in wider windows.
const COLUMN: i32 = 1000;
/// The space around a row's text, inside its highlight.
const PAD: i32 = 12;
/// The height of the line above a comment's text.
const LINE: i32 = 20;
/// The space kept for the number of replies, after a comment's details.
const REPLIES: i32 = 110;
const STEP: i32 = 80;

pub enum Update {
    Video(Video),
    /// The top comments, and whether their replies are still to come.
    Comments { comments: Option<Vec<Comment>>, more: bool },
    /// The comments again, with replies.
    Replies(Option<Vec<Comment>>),
    Failed(String),
}
struct Row {
    /// The space above this row, unless it is the first.
    gap: i32,
    top: i32,
    height: i32,
    /// The height of everything but the text.
    extra: i32,
    indent: i32,
    /// The description's heading has none.
    body: Option<pango::Layout>,
    /// The heading's or the comment's first line: a name and details.
    head: Option<(String, String)>,
    /// Rows of the description have none.
    thread: Option<usize>,
    /// How many replies can be shown or hidden here.
    replies: usize,
}
#[derive(Default)]
struct List {
    rows: Vec<Row>,
    selected: usize,
    scroll: i32,
    view: i32,
    /// The row and scroll that paging left, and the exact height it aimed for, so that pages do not drift.
    paged: Option<(usize, i32, i32)>,
}
pub struct Info {
    size: (i32, i32),
    fonts: pango::Context,
    video: Option<Video>,
    /// Each thread is a comment and its replies.
    threads: Option<Vec<Vec<Comment>>>,
    /// Replies are still loading.
    waiting: bool,
    expanded: HashSet<usize>,
    described: bool,
    /// The comment row to return to from the description.
    back: usize,
    list: List,
    notice: Option<(u32, String)>,
    failed: bool,
    pub closed: bool,
    _job: Job,
}

/// Where the web addresses are in a text.
fn links(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find("http").map(|i| at + i) {
        let rest = &text[start..];
        let end = rest.find(|c: char| c.is_whitespace() || "<>\"".contains(c)).unwrap_or(rest.len());
        let mut link = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'']);
        // Keep a closing parenthesis only if it belongs to the address.
        if link.ends_with(')') && !link.contains('(') {
            link = link.trim_end_matches(')');
        }
        let host = link.strip_prefix("https://").or(link.strip_prefix("http://"));
        if host.is_some_and(|host| !host.is_empty()) {
            found.push(start..start + link.len());
            at = start + link.len();
        } else {
            at = start + 4;
        }
    }
    found
}
/// Like YouTube: 987, 1.2K, 34K, 5.6M.
fn count(n: u64) -> String {
    let (unit, suffix) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (1_000, "K"),
        1_000_000..1_000_000_000 => (1_000_000, "M"),
        _ => (1_000_000_000, "B"),
    };
    match (n / unit, n % unit * 10 / unit) {
        (whole @ 0..10, tenth @ 1..) => format!("{whole}.{tenth}{suffix}"),
        (whole, _) => format!("{whole}{suffix}"),
    }
}
fn plural(n: u64, noun: &str) -> String {
    format!("{} {noun}{}", count(n), if n == 1 { "" } else { "s" })
}
fn group(comments: Vec<Comment>) -> Vec<Vec<Comment>> {
    let (roots, replies): (Vec<_>, Vec<_>) =
        comments.into_iter().partition(Comment::is_root);
    let mut threads: Vec<Vec<Comment>> = roots.into_iter().map(|root| vec![root]).collect();
    attach(&mut threads, replies);
    threads
}
/// Add replies to their threads, most liked first.
fn attach(threads: &mut [Vec<Comment>], replies: Vec<Comment>) {
    for reply in replies.into_iter().filter(|c| !c.is_root()) {
        // The parent can be another reply, but on YouTube every reply's id starts with its thread's.
        let root = reply.id.split('.').next();
        if let Some(thread) = threads.iter_mut().find(|t| Some(&t[0].id) == reply.parent.as_ref() || Some(t[0].id.as_str()) == root) {
            thread.push(reply);
        }
    }
    for thread in threads {
        thread[1..].sort_by_key(|c| std::cmp::Reverse(c.like_count));
    }
}
fn run(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    match command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        _ => bail!("{name} failed"),
    }
}

impl Comment {
    fn is_root(&self) -> bool {
        self.parent.as_deref().is_none_or(|parent| parent == "root")
    }
    fn head(&self) -> (String, String) {
        let mut details = Vec::new();
        if self.is_pinned == Some(true) {
            details.push("Pinned".into());
        }
        if self.author_is_uploader == Some(true) {
            details.push("Creator".into());
        }
        if let Some(likes) = self.like_count {
            details.push(plural(likes, "like"));
        }
        details.extend(self.time.clone());
        (self.author.clone().unwrap_or("Unknown author".into()), details.join("  ·  "))
    }
}
impl Video {
    fn stats(&self) -> String {
        let date = self.upload_date.as_ref().map(|d| match (d.get(..4), d.get(4..6), d.get(6..)) {
            (Some(year), Some(month), Some(day)) => format!("{year}-{month}-{day}"),
            _ => d.clone(),
        });
        let stats = [self.view_count.map(|n| plural(n, "view")), self.like_count.map(|n| plural(n, "like")), self.comment_count.map(|n| plural(n, "comment")), date];
        stats.into_iter().flatten().collect::<Vec<_>>().join("  ·  ")
    }
}

impl Row {
    fn new(fonts: &pango::Context, indent: i32, text: &str) -> Self {
        let body = layout(fonts, "12", text);
        body.set_wrap(pango::WrapMode::WordChar);
        body.set_spacing(2 * SCALE);
        let colors = pango::AttrList::new();
        for link in links(text) {
            let part = |shift: u32| ((ACCENT >> shift) & 255) as u16 * 257;
            let mut tint = pango::AttrColor::new_foreground(part(16), part(8), part(0));
            tint.set_start_index(link.start as u32);
            tint.set_end_index(link.end as u32);
            colors.insert(tint);
        }
        body.set_attributes(Some(&colors));
        Row { gap: 0, top: 0, height: 0, extra: 8, indent, body: Some(body), head: None, thread: None, replies: 0 }
    }
    fn bottom(&self) -> i32 {
        self.top + self.height
    }
}
impl List {
    /// Place the rows in a column this wide.
    fn arrange(&mut self, width: i32) {
        self.paged = None;
        let mut y = 0;
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.height = row.extra;
            if let Some(body) = &row.body {
                body.set_width((width - 24 - 2 * PAD - row.indent) * SCALE);
                row.height += body.pixel_size().1;
            }
            row.top = if i > 0 { y + row.gap } else { 0 };
            y = row.bottom();
        }
    }
    fn total(&self) -> i32 {
        self.rows.last().map_or(0, Row::bottom)
    }
    fn scroll_by(&mut self, pixels: i32) {
        self.scroll = (self.scroll + pixels).clamp(0, (self.total() - self.view).max(0));
    }
    /// Select a row and scroll just enough to show it, starting from its near end if it is too tall.
    fn select(&mut self, row: usize) {
        let Some(&Row { top, height, .. }) = self.rows.get(row) else {
            return;
        };
        let up = row < self.selected;
        self.selected = row;
        let (first, last) = (top, top + height - self.view);
        self.scroll = match (height > self.view, up) {
            (true, true) => last,
            (true, false) => first,
            _ => self.scroll.min(first).max(last),
        };
        self.scroll_by(0);
    }
    fn step(&mut self, down: bool) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        let (start, end) = (self.scroll, self.scroll + self.view);
        let visible = row.top < end && row.bottom() > start;
        // Read to the end of a tall row before leaving it.
        if !visible {
            self.select(self.selected);
        } else if down && row.bottom() > end {
            self.scroll_by(STEP.min(row.bottom() - end));
        } else if !down && row.top < start {
            self.scroll_by(-STEP.min(start - row.top));
        } else if down {
            self.select((self.selected + 1).min(self.rows.len() - 1));
        } else {
            self.select(self.selected.saturating_sub(1));
        }
    }
    /// Move half a page like vim: the selection keeps its place in the window, except at the ends.
    fn page(&mut self, down: bool) {
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        let (start, end) = (self.scroll, self.scroll + self.view);
        let from = match self.paged {
            Some((selected, scroll, y)) if (selected, scroll) == (self.selected, self.scroll) => y,
            // The middle of what is visible of the row, or the window's edge nearest to it.
            _ => (row.top.clamp(start, end - 1) + row.bottom().clamp(start, end - 1)) / 2,
        };
        let half = if down { self.view / 2 } else { -self.view / 2 };
        let y = (from + half).clamp(0, (self.total() - 1).max(0));
        self.scroll_by(half);
        let (start, end) = (self.scroll, self.scroll + self.view);
        let fits = |i: usize| self.rows.get(i).is_some_and(|r| r.top >= start && r.bottom() <= end);
        let mut i = self.rows.iter().position(|r| r.bottom() > y).unwrap_or(self.rows.len() - 1);
        // Prefer a neighbor to a row that is cut off, but never go backwards for it.
        if self.rows[i].top < start && (down || i < self.selected) && fits(i + 1) {
            i += 1;
        } else if self.rows[i].bottom() > end && (!down || i > self.selected) && i > 0 && fits(i - 1) {
            i -= 1;
        }
        self.selected = i;
        self.paged = Some((i, self.scroll, y));
    }
}

impl Info {
    pub fn new(url: &str, send: Sender<Update>) -> Result<Self> {
        Ok(Self {
            size: (0, 0),
            fonts: FontMap::default().create_context(),
            video: None,
            threads: None,
            waiting: false,
            expanded: HashSet::new(),
            described: false,
            back: 0,
            list: List::default(),
            notice: None,
            failed: false,
            closed: false,
            _job: fetch::start(url, send),
        })
    }
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Video(video) => {
                self.video = Some(video);
                self.fill();
            }
            Update::Comments { comments, more } => {
                self.waiting = more;
                self.threads = Some(group(comments.unwrap_or_default()));
                self.fill();
                // Start at the comments, unless the description is being read.
                if !self.described {
                    self.list.select(self.first_comment());
                }
            }
            Update::Replies(Some(comments)) => {
                self.waiting = false;
                self.add_replies(comments);
            }
            Update::Replies(None) => {
                self.waiting = false;
                self.notice = Some((RED, "Could not load replies".into()));
            }
            Update::Failed(error) => {
                self.notice = Some((RED, error));
                self.failed = true;
            }
        }
    }
    /// Add replies to the threads already shown, without moving what is being read.
    fn add_replies(&mut self, comments: Vec<Comment>) {
        let place = |list: &List| list.rows.get(list.selected).map(|row| (row.thread, row.top - list.scroll));
        let before = place(&self.list);
        if let Some(threads) = &mut self.threads {
            // The order can differ between requests, so match by id and keep the order shown.
            attach(threads, comments);
        }
        self.fill();
        // Until now each thread was one row, so `back` was also the number of its thread.
        let root = |list: &List, thread| list.rows.iter().position(|row| row.thread == Some(thread));
        self.back = root(&self.list, self.back).map_or(0, |row| row - self.first_comment());
        if let Some((thread, offset)) = before {
            if let Some(row) = thread.and_then(|thread| root(&self.list, thread)) {
                self.list.selected = row;
            }
            self.list.scroll = self.list.rows[self.list.selected].top - offset;
            self.list.scroll_by(0);
        }
    }
    fn description(&self) -> &str {
        self.video.as_ref().and_then(|video| video.description.as_deref()).unwrap_or_default().trim()
    }
    fn fill(&mut self) {
        let mut rows = Vec::new();
        let description = self.description();
        if !description.is_empty() {
            let (arrow, preview) = if self.described { ("▾", "") } else { ("▸", description.lines().next().unwrap()) };
            let head = Some((format!("{arrow} Description"), preview.into()));
            rows.push(Row { gap: 0, top: 0, height: 0, extra: 34, indent: 0, body: None, head, thread: None, replies: 0 });
        }
        if self.described {
            let mut gap = 0;
            for line in description.lines() {
                if line.trim().is_empty() {
                    gap = 12;
                } else {
                    rows.push(Row { gap, ..Row::new(&self.fonts, 0, line.trim_end()) });
                    gap = 0;
                }
            }
        }
        for (i, thread) in self.threads.iter().flatten().enumerate() {
            let shown = if self.expanded.contains(&i) { thread.len() } else { 1 };
            for (j, comment) in thread[..shown].iter().enumerate() {
                let indent = if j > 0 { 28 } else { 0 };
                let mut row = Row::new(&self.fonts, indent, comment.text.as_deref().unwrap_or("[No text]").trim());
                row.head = Some(comment.head());
                row.thread = Some(i);
                row.replies = if j == 0 { thread.len() - 1 } else { 0 };
                row.gap = if i == 0 && j == 0 { 14 } else { 4 };
                row.extra += LINE + 8;
                rows.push(row);
            }
        }
        self.list.rows = rows;
        self.list.arrange(self.column().1);
    }
    /// The row of the first comment, or the last row if there are none.
    fn first_comment(&self) -> usize {
        let rows = &self.list.rows;
        rows.iter().position(|row| row.thread.is_some()).unwrap_or(rows.len().saturating_sub(1))
    }
    /// Show or hide the replies of the selected comment's thread, or the description.
    fn toggle(&mut self) {
        let Some(row) = self.list.rows.get(self.list.selected) else {
            return;
        };
        let Some(thread) = row.thread else {
            self.described = !self.described && !self.description().is_empty();
            self.fill();
            return self.list.select(0);
        };
        if !self.expanded.remove(&thread) {
            self.expanded.insert(thread);
        }
        self.fill();
        if let Some(root) = self.list.rows.iter().position(|row| row.thread == Some(thread)) {
            self.list.select(root);
        }
    }
    /// Open the description from anywhere, or close it and return to the comment.
    fn toggle_description(&mut self) {
        if self.description().is_empty() {
            return;
        }
        let first = self.first_comment();
        if let Some(Row { thread: Some(_), .. }) = self.list.rows.get(self.list.selected) {
            self.back = self.list.selected - first;
        }
        self.described = !self.described;
        self.fill();
        self.list.select(if self.described { 0 } else { self.first_comment() + self.back });
    }
    fn selected_text(&self) -> Option<String> {
        let row = self.list.rows.get(self.list.selected)?;
        Some(row.body.as_ref().map_or(self.description().into(), |body| body.text().to_string()))
    }
    fn copy(&mut self) {
        if let Some(text) = self.selected_text() {
            self.notice = Some(match run(Command::new("wl-copy").args(["--", &text])) {
                Ok(()) => (GREEN, "Copied".into()),
                Err(error) => (RED, error.to_string()),
            });
        }
    }
    /// Open the selected row's first link.
    fn open(&mut self) {
        let Some(text) = self.selected_text() else {
            return;
        };
        let Some(link) = links(&text).into_iter().next() else {
            self.notice = Some((DIM, "No link here".into()));
            return;
        };
        match run(Command::new("xdg-open").arg(&text[link])) {
            Ok(()) => self.notice = Some((GREEN, "Opened".into())),
            Err(error) => self.notice = Some((RED, error.to_string())),
        }
    }
    pub fn key(&mut self, key: K, mods: Modifiers) {
        if !self.failed {
            self.notice = None;
        }
        let list = &mut self.list;
        match key {
            K::n if mods.ctrl => list.step(true),
            K::p if mods.ctrl => list.step(false),
            // n is also the key that opens this from mpv.
            K::Escape | K::q | K::n => self.closed = true,
            K::j | K::Down => list.step(true),
            K::k | K::Up => list.step(false),
            K::d if mods.ctrl => list.page(true),
            K::u if mods.ctrl => list.page(false),
            K::Page_Down => list.page(true),
            K::Page_Up => list.page(false),
            K::g | K::Home => list.select(0),
            K::G | K::End => {
                list.select(list.rows.len().saturating_sub(1));
                list.scroll_by(list.total());
            }
            K::Tab => self.toggle_description(),
            K::space | K::Return | K::KP_Enter => self.toggle(),
            K::o => self.open(),
            K::y => self.copy(),
            _ => (),
        }
    }
    pub fn repeats(&self, key: K, mods: Modifiers) -> bool {
        matches!(key, K::j | K::k | K::Down | K::Up | K::Page_Down | K::Page_Up)
            || mods.ctrl && matches!(key, K::n | K::p | K::d | K::u)
    }
    /// The left edge and width of the text column.
    fn column(&self) -> (i32, i32) {
        let width = self.size.0.min(COLUMN);
        ((self.size.0 - width) / 2, width)
    }
    /// Select a row. Clicking the selected one, or the description's heading, toggles it.
    pub fn click(&mut self, _: i32, y: i32) {
        let list = &mut self.list;
        if !(HEADER..HEADER + list.view).contains(&y) {
            return;
        }
        let y = y - HEADER + list.scroll;
        if let Some(i) = list.rows.iter().position(|r| (r.top..r.bottom()).contains(&y)) {
            let again = list.selected == i && list.rows[i].thread.is_some();
            list.selected = i;
            if again || list.rows[i].body.is_none() {
                self.toggle();
            }
        }
    }
    pub fn scroll(&mut self, pixels: i32) {
        self.list.scroll_by(pixels);
    }
    pub fn animating(&self) -> bool {
        !self.failed && self.threads.is_none()
    }
    pub fn title(&self) -> Option<&str> {
        self.video.as_ref()?.title.as_deref()
    }
    pub fn resize(&mut self, size: (i32, i32)) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.list.arrange(self.column().1);
        self.list.view = (size.1 - HEADER - FOOTER).max(1);
        self.list.select(self.list.selected); // Keep it in sight.
    }
    pub fn paint(&self, c: &Context, (width, height): (i32, i32), seconds: f64) -> Result<()> {
        color(c, BG, 1.);
        c.paint()?;
        self.header(c);
        let (list, view, (left, column)) = (&self.list, self.list.view, self.column());
        c.save()?;
        c.translate(0., HEADER as f64);
        c.rectangle(0., 0., width as f64, view as f64);
        c.clip();
        for (i, row) in list.rows.iter().enumerate() {
            if row.bottom() > list.scroll && row.top < list.scroll + view {
                self.row(c, row, (left + 12, row.top - list.scroll, column - 24), i == list.selected)?;
            }
        }
        let y = list.total() - list.scroll + 24;
        if self.animating() {
            spinner(c, (left + 32, y), seconds)?;
            let what = if self.video.is_some() { "Loading comments…" } else { "Loading…" };
            text(c, "12", DIM, (left + 50, y, column - 74), what);
        } else if self.threads.as_ref().is_some_and(Vec::is_empty) {
            text(c, "12", DIM, (left + 24, y, column - 48), "No comments");
        }
        let (shown, total) = (view as f64, list.total() as f64);
        if total > shown {
            color(c, DIM, 0.7);
            c.rectangle((width - 7) as f64, shown * list.scroll as f64 / total, 3., shown * shown / total);
            c.fill()?;
        }
        c.restore()?;
        let (tint, hint) = self.notice.as_ref().map_or(
            (DIM, "j/k move    Space expand    Tab description    Ctrl-d/u page    g/G ends    o open link    y copy    Esc close"),
            |(tint, notice)| (*tint, notice.as_str()),
        );
        text(c, "11", tint, (left + 24, height - FOOTER / 2 - 1, column - 48), hint);
        Ok(())
    }
    fn header(&self, c: &Context) {
        let (left, width) = self.column();
        let (left, right) = (left + 24, left + width - 24);
        let Some(video) = &self.video else {
            text(c, "Bold 15", BRIGHT, (left, HEADER / 2 + 2, right - left), "Video info");
            return;
        };
        text(c, "Bold 14", BRIGHT, (left, 22, right - left), video.title.as_deref().unwrap_or("Unknown title"));
        let channel = video.channel.as_ref().or(video.uploader.as_ref());
        let x = left + 14 + text(c, "Bold 11", ACCENT, (left, 45, 160), channel.map_or("Unknown channel", |c| c));
        let mut stats = video.stats();
        if self.waiting {
            stats += "  ·  Loading replies…";
        }
        text(c, "11", DIM, (x, 45, right - x), &stats);
    }
    fn row(&self, c: &Context, row: &Row, (x, y, w): (i32, i32, i32), selected: bool) -> Result<()> {
        if selected {
            rounded(c, x, y, w, row.height, 10.);
            color(c, SELECTED, 1.);
            c.fill_preserve()?;
            color(c, ACCENT, 1.);
            c.set_line_width(1.);
            c.stroke()?;
        }
        let (left, right) = (x + PAD + row.indent, x + w - PAD);
        let mut top = y + 4;
        if row.indent > 0 {
            color(c, BORDER, 1.);
            c.rectangle((left - 14) as f64, (y + 6) as f64, 2., (row.height - 12) as f64);
            c.fill()?;
        }
        if let Some((author, details)) = &row.head {
            top += 4;
            let width = text(c, "Bold 11", ACCENT, (left, top + LINE / 2 - 1, 260), author);
            let x = left + width + 12;
            // The replies load later, so they go on this line, where they do not change the row's height.
            let space = if row.thread.is_some() { REPLIES } else { 0 };
            let width = text(c, "11", DIM, (x, top + LINE / 2 - 1, right - x - space), details);
            if row.replies > 0 {
                let open = row.thread.is_some_and(|thread| self.expanded.contains(&thread));
                let label = match row.replies {
                    1 => "1 reply".into(),
                    n => format!("{n} replies"),
                };
                let label = format!("{} {label}", if open { "▾" } else { "▸" });
                let x = if width > 0 { x + width + 12 } else { x };
                text(c, "11", ACCENT, (x, top + LINE / 2 - 1, right - x), &label);
            }
            top += LINE;
        }
        color(c, if selected { BRIGHT } else { TEXT }, 1.);
        if let Some(body) = &row.body {
            c.move_to(left as f64, top as f64);
            show_layout(c, body);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_counts() {
        let counts = [987, 1_000, 1_290, 34_900, 5_600_000, 1_847_339_235].map(count);
        assert_eq!(counts, ["987", "1K", "1.2K", "34K", "5.6M", "1.8B"]);
    }
    #[test]
    fn attaches_replies_to_shown_threads() {
        let parse = |json: &str| serde_json::from_str::<Vec<Comment>>(json).unwrap();
        let mut threads = group(parse(r#"[{"id":"a","parent":"root"},{"id":"b","parent":"root"}]"#));
        // The second request has another order, and a thread that the first did not.
        attach(&mut threads, parse(r#"[{"id":"b","parent":"root"},{"id":"b.1","parent":"b","like_count":1},
            {"id":"b.2","parent":"b.1","like_count":5},{"id":"c","parent":"root"},{"id":"c.1","parent":"c"},{"id":"a","parent":"root"}]"#));
        let ids: Vec<Vec<_>> = threads.iter().map(|t| t.iter().map(|c| c.id.as_str()).collect()).collect();
        assert_eq!(ids, [vec!["a"], vec!["b", "b.2", "b.1"]]);
    }
    fn list(heights: &[i32], view: i32) -> List {
        let row = |&extra| Row { gap: 4, top: 0, height: 0, extra, indent: 0, body: None, head: None, thread: None, replies: 0 };
        let mut list = List { rows: heights.iter().map(row).collect(), view, ..List::default() };
        list.arrange(COLUMN);
        list
    }
    #[test]
    fn pages_keep_the_selection_in_place() {
        let mut list = list(&[60, 90, 40, 120, 70].repeat(20), 600);
        list.select(3);
        let place = |list: &List| list.rows[list.selected].top - list.scroll;
        let before = place(&list);
        for _ in 0..10 {
            list.page(true);
            assert!((place(&list) - before).abs() <= 120);
        }
        assert_eq!(list.scroll, 3000);
        for _ in 0..10 {
            list.page(false);
        }
        assert_eq!((list.selected, list.scroll), (3, 0));
        // At the ends, only the selection can move.
        list.page(false);
        assert_eq!((list.selected, list.scroll), (0, 0));
        for _ in 0..40 {
            list.page(true);
        }
        assert_eq!((list.selected, list.scroll), (99, list.total() - 600));
    }
    #[test]
    fn pages_through_tall_rows() {
        let mut list = list(&[60, 2000, 60, 60, 900, 60], 600);
        for down in [true, false] {
            for _ in 0..20 {
                let before = list.selected;
                list.page(down);
                assert!(if down { list.selected >= before } else { list.selected <= before });
                let row = &list.rows[list.selected];
                assert!(row.bottom() > list.scroll && row.top < list.scroll + 600);
            }
            assert_eq!(list.selected, if down { 5 } else { 0 });
        }
    }
    #[test]
    fn finds_links() {
        let text = "é (see https://a.b/c). http://x.y/z_(w), https:// httpd";
        let found: Vec<_> = links(text).into_iter().map(|link| &text[link]).collect();
        assert_eq!(found, ["https://a.b/c", "http://x.y/z_(w)"]);
    }
}
