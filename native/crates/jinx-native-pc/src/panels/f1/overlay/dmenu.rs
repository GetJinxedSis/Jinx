//! Darner's settings menu (F1) as Darner draws it (its `host/menu.rs`, `render_hits`): a dark
//! box a little more violet to the right, a frame and the pink-to-cyan line along its top; the
//! title and how the box closes; the tabs across, the one shown filled with the gradient and Q
//! and E in boxes at either end; the rows of the tab on the left, the row picked lit by the
//! gradient with a pink edge, a switch for what is off or on and `< value >` with its place
//! among the values for the rest; beside them what the row picked is and does, the values it
//! takes with the current one marked; the build under the title, the note at the foot.
//!
//! What the box shows comes from the menu's own state (`darner-hle`'s settings, which keeps
//! the rows, their values and the keys) as a [`MenuView`]; this file only lays it out and
//! paints it ([`super::dfont`]) into a picture the overlay blends over the middle of the
//! picture ([`super::show_painted`]).

use std::sync::Mutex;

use super::dfont::{CarbonColors, Canvas, Face, IconKind, Rgb, border, carbon, layout_scale, mix, tab_icon_meta, ui_scale};

/// What a value is, for its colour (Darner's `value_colour`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// On, shown, a frame-generation factor: mint.
    On,
    /// Off, none, the default left as it is: muted.
    Off,
    /// A choice of the picture's size, console or preset: cyan.
    Choice,
    /// Anything else.
    Plain,
}

/// A tag beside a row's value, in one of the box's accents: good (mint), a warning (amber),
/// bad (coral), a fact (cyan) or quiet (muted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Good,
    Warn,
    Bad,
    Info,
    Quiet,
}

fn mark_colour(mark: Mark, pal: &CarbonColors) -> Rgb {
    match mark {
        Mark::Good => pal.ok,
        Mark::Warn => pal.warn,
        Mark::Bad => pal.danger,
        Mark::Info => pal.accent_hi,
        Mark::Quiet => pal.muted,
    }
}

/// Beside the values: what the game runs at now (a big figure, a line under it, and how full
/// the card's memory is, with its line).
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub title: String,
    pub figure: String,
    pub line: String,
    pub memory: Option<f32>,
    /// What the game needs of it leaves hardly any room.
    pub memory_full: bool,
    pub memory_line: String,
}

/// Beside the values: the rows changed that wait for a restart, and how to restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub title: String,
    pub rows: Vec<String>,
    pub how: String,
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuRow {
    /// A section's name over its rows.
    Heading(String),
    /// A setting: its name, its value and the value's tone, a switch when it is off or on
    /// (`toggle`), its place among its values (from 1) otherwise; `pending`: changed, taking
    /// effect at the next start (a `*` after its name, as Darner marks a changed row); `dim`:
    /// it does nothing as the rest stand, or is fixed elsewhere.
    Setting {
        label: String,
        value: String,
        tone: Tone,
        toggle: Option<bool>,
        place: Option<(usize, usize)>,
        pending: bool,
        dim: bool,
        /// Tags between the name and the value (untested, restart, a key used twice...).
        tags: Vec<(String, Mark)>,
        /// How it is drawn: as any setting, or as a button.
        kind: RowKind,
    },
}

/// How a [`MenuRow::Setting`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowKind {
    #[default]
    Plain,
    /// Done rather than set: its value is a button.
    Action,
}

/// A place on the action bar under the list. The triggers on the left ([`ActionBar::menus`],
/// by index) open a menu upward; the right group is the design's fixed one: the zip link,
/// CLOSE, and the save button's main part act at once, its chevron opens a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarSpot {
    Menu(usize),
    Zip,
    Close,
    Save,
    /// The save button's chevron: its menu (restart, close the game).
    SaveMore,
}

impl BarSpot {
    /// The places of a bar with `menus` triggers, left to right: the order Left and Right
    /// move in.
    pub fn order(menus: usize) -> Vec<BarSpot> {
        (0..menus).map(BarSpot::Menu).chain([BarSpot::Zip, BarSpot::Close, BarSpot::Save, BarSpot::SaveMore]).collect()
    }

    /// Whether it opens a menu rather than acting.
    pub fn opens_menu(self) -> bool {
        matches!(self, BarSpot::Menu(_) | BarSpot::SaveMore)
    }
}

/// A trigger on the bar's left: its label in bold, after an optional plain prefix (the
/// profile trigger's "PROFILE" before the name playing).
#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    pub prefix: Option<String>,
    pub label: String,
}

/// How an entry of a bar menu is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryLook {
    Plain,
    /// Amber: it undoes the player's choices.
    Warn,
    /// A profile: the dot marks the one playing.
    Radio(bool),
    /// Lined up with the profiles' names under them (ADD PROFILE).
    UnderRadios,
}

/// A line of a bar menu.
#[derive(Clone, Debug, PartialEq)]
pub enum BarLine {
    /// An entry: its label, a hint at its right (may be empty) and its look.
    Entry { label: String, hint: String, look: EntryLook },
    Divider,
}

/// The menu open over the list, from the bar place `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct BarMenu {
    pub from: BarSpot,
    pub header: Option<String>,
    pub lines: Vec<BarLine>,
    /// Which of `lines` has the keyboard's (or the mouse's) focus.
    pub focus: Option<usize>,
    /// The panel's least width in units (wider when an entry needs it).
    pub min_width: f32,
}

/// The action bar under the list: its labels, the place with the focus, the menu open.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionBar {
    /// The triggers on the left, in order ([`BarSpot::Menu`] indexes them).
    pub menus: Vec<Trigger>,
    pub zip: String,
    pub close: String,
    pub save: String,
    pub focus: Option<BarSpot>,
    pub open: Option<BarMenu>,
    /// The Save data menu among [`ActionBar::menus`]: a button of the simple footer too.
    pub save_data: Option<usize>,
}

/// The reset question over the box: its title, its text, and the two answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub title: String,
    pub text: String,
    pub yes: String,
    pub no: String,
}

/// The text box over the box: what it is for, the text typed, the keyboard's keys (five
/// lines of ten, then a line of five two wide), the key the pad is on, and how to work it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub title: String,
    pub text: String,
    pub keys: Vec<String>,
    pub at: usize,
    pub hint: String,
}

/// What the box shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuView {
    /// The key or pad button the foot's Tools link names (T, View, Create).
    pub tools_key: &'static str,
    /// What that key does there: Tools (T), or Expert mode (a pad's View).
    pub tools_label: &'static str,
    pub scale:u32,
    pub phase:u8,
    pub preview:bool,
    pub graph:Vec<[f32;3]>,
    pub compact:bool,
    /// The box as a column down the left edge (F1 > Display and info > Menu > Menu layout):
    /// narrow and the output's full height, the description under the list.
    pub dock: bool,
    /// The column against the right edge instead.
    pub dock_right: bool,
    pub shortcut: Option<Hit>,
    pub expert: bool,
    pub expert_label: String,
    pub optimize_label: String,
    pub presets: Option<(usize, Vec<String>)>,
    pub title: String,
    /// How the box closes and what the keys do, right of the title.
    pub hint: String,
    pub tabs: Vec<String>,
    pub tab: usize,
    /// The tab under the mouse, lit as a desktop tab is on hover.
    pub hover_tab: Option<usize>,
    /// The list's first row as the menu left it (none: from the picked row), and whether the
    /// picked row may be off it (the wheel scrolled the page, not the selection).
    pub top: Option<(usize, bool)>,
    pub rows: Vec<MenuRow>,
    /// Which of `rows` is picked.
    pub picked: usize,
    /// Beside the list: the row picked, what it does, the values it takes (each with whether
    /// it is the current one), and notes (a note's part after a tab is plain help).
    pub about_title: String,
    pub about: String,
    pub values: Vec<(String, bool)>,
    /// The value the cursor is on while one is chosen from the list (Enter opened it).
    pub choosing: Option<usize>,
    pub notes: Vec<String>,
    /// The note at the foot (what a change did, or that a restart is wanted).
    pub note: String,
    /// The build, as the F3 panel names it.
    pub build: String,
    pub question: Option<Question>,
    /// The text box (F1's typing), over everything while it is open.
    pub text_box: Option<TextBox>,
    /// How much of the box's ground the game shows through, in percent.
    pub see: u8,
    /// The text's own scale (1 the reference).
    pub text: f32,
    /// The QUICK tab: its first `quick` settings drawn as cards, three a line, over the list.
    pub quick: usize,
    /// The search box right of the title: the words typed (none: closed, `search_hint` shown).
    pub search: Option<String>,
    pub search_hint: String,
    /// Under the values beside the list.
    pub live: Option<Live>,
    pub waiting: Option<Waiting>,
    /// The keys in the boxes at either end of the tabs ("Q" and "E", "LB" and "RB", "L1" and
    /// "R1": the device last used).
    pub prev_key: String,
    pub next_key: String,
    /// The picked QUICK card is taken: its value shows its arrows (left and right change it).
    pub editing: bool,
    /// The action bar under the list (none: the list runs to the foot).
    pub bar: Option<ActionBar>,
}

/// The box in units: its size, the list (its left and right, the first row's top, a row's
/// height and how many rows show), and the description beside it.
const BOX_W: f32 = 1180.0;
const BOX_H: f32 = 700.0;
const LIST_LEFT: f32 = 24.0;
const LIST_RIGHT: f32 = 760.0;
const LIST_TOP: f32 = 136.0;
const ROW_H: f32 = 44.0;
const ROWS: usize = 11;
/// The rows shown over the action bar, and the bar's top: 22 under the tenth row and 20
/// over the foot's line, as the design puts it (one line always, so the box never grows).
const ROWS_OVER_BAR: usize = 10;
const BAR_TOP: f32 = 598.0;
const ABOUT_LEFT: f32 = 800.0;
const FOOT_LINE: f32 = 652.0;
/// The middle of the foot's text.
const FOOT_TEXT: f32 = 674.0;


/// The action bar's measures in units (the design's px on a 1200 px panel, near enough the
/// box's 1180): its height, the room between its places, between the save button's two
/// parts, a pill's padding left and right of its label and the chevron (8 by 5) with its gap.
const BAR_H: f32 = 34.0;
const BAR_GAP: f32 = 10.0;
const SPLIT_GAP: f32 = 1.5;
const CHEVRON_W: f32 = 8.0;
const CHEVRON_H: f32 = 5.0;
/// A bar menu: its room over the bar, padding, an entry's height and inner padding, a
/// divider's height (1 and 5 above and under), the header's, the profiles' dot and the gap
/// after it.
const MENU_OFFSET: f32 = 8.0;
const MENU_PAD: f32 = 6.0;
const ENTRY_H: f32 = 34.0;
const ENTRY_PAD: f32 = 12.0;
const DIVIDER_H: f32 = 11.0;
const HEADER_H: f32 = 26.0;
const DOT: f32 = 6.0;
const DOT_GAP: f32 = 9.0;

/// The scale and size of the box for a picture `height` lines high: pixels a unit (1 at 1080
/// lines), and the box's width and height.
fn layout(height: u32) -> (f32, u32, u32) {
    let k = layout_scale(ui_scale(height.max(1))) as f32 / 117.0;
    (k, (BOX_W * k).round() as u32, (BOX_H * k).round() as u32)
}

/// The column's width in units: 56 px vertical icon rail + 444 px content column.
const DOCK_W: f32 = 500.0;
/// Slim vertical icon rail width in docked mode.
const RAIL_W: f32 = 56.0;
/// Compact bottom key-hint bar height in units.
const HINT_H: f32 = 28.0;
/// How far the docked content starts from the drawer's left edge.
const DOCK_CONTENT_LEFT: f32 = RAIL_W + 14.0;
/// How far the docked content stops before the drawer's right edge.
const DOCK_CONTENT_PAD_R: f32 = 14.0;
/// Compact docked row height in units.
const DOCK_ROW_H: f32 = 38.0;
/// Carbon Peek mode floating pill dimensions in units.
const PEEK_W: f32 = 276.0;
const PEEK_H: f32 = 40.0;

/// Where the box's parts sit, in units: the middle box (the constants above) or the column.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geo {
    dock: bool,
    w: f32,
    h: f32,
    list_right: f32,
    list_top: f32,
    rows: usize,
    rows_over_bar: usize,
    /// The bar's line (the right group's in the column), and the menus' line.
    bar_top: f32,
    menus_top: f32,
    about_left: f32,
    about_top: f32,
    foot_line: f32,
    foot_text: f32,
    /// How far the tabs and everything under them move down.
    shift: f32,
}

impl Geo {
    fn boxed() -> Self {
        Geo {
            dock: false,
            w: BOX_W,
            h: BOX_H,
            list_right: LIST_RIGHT,
            list_top: LIST_TOP,
            rows: ROWS,
            rows_over_bar: ROWS_OVER_BAR,
            bar_top: BAR_TOP,
            menus_top: BAR_TOP,
            about_left: ABOUT_LEFT,
            about_top: 140.0,
            foot_line: FOOT_LINE,
            foot_text: FOOT_TEXT,
            shift: 0.0,
        }
    }

    /// The Carbon docked side-drawer for an output `out_h` units high: 56 px icon rail,
    /// precision header + live FPS/VRAM badge + toolbar, list with inline detail strip,
    /// compact action bar, and 28 px key-hint bar.
    fn docked(out_h: f32) -> Self {
        let h = out_h.max(BOX_H);
        let foot_line = h - HINT_H;
        let bar_top = foot_line - BAR_H - 6.0;
        let menus_top = bar_top - BAR_H - 6.0;
        let list_top = 112.0;
        let detail_reserve = 92.0;
        let room = (menus_top - detail_reserve - list_top).max(DOCK_ROW_H * 4.0);
        let rows = ((room / DOCK_ROW_H).floor() as usize).max(4);
        Geo {
            dock: true,
            w: DOCK_W,
            h,
            list_right: DOCK_W - DOCK_CONTENT_PAD_R - 8.0,
            list_top,
            rows,
            rows_over_bar: rows,
            bar_top,
            menus_top,
            about_left: DOCK_CONTENT_LEFT,
            about_top: list_top + rows as f32 * DOCK_ROW_H + 8.0,
            foot_line,
            foot_text: foot_line + HINT_H * 0.5,
            shift: 0.0,
        }
    }
}

/// The column's rows when the box last painted was the column (0: the middle box).
static DOCK_ROWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The first row shown of `total` so that `at` shows, with a row of context under it when
/// there is one, `shown` rows at once.
fn first_shown(at: usize, total: usize, shown: usize) -> usize {
    if total <= shown {
        0
    } else {
        (at + 2).saturating_sub(shown).min(total - shown)
    }
}

/// The list's first row: where the menu left it while the picked row is on it (hovering a
/// row, or the wheel, never moves the list), else the least move that shows the picked row.
pub fn list_top(top: Option<(usize, bool)>, at: Option<usize>, total: usize, shown: usize) -> usize {
    let most = total.saturating_sub(shown);
    // The bar has the focus (no row picked): the list stays where it is.
    let Some(at) = at else { return top.map_or(0, |(t, _)| t.min(most)) };
    match top {
        None => first_shown(at, total, shown),
        Some((t, free)) => {
            let t = t.min(most);
            if free || (at >= t && at < t + shown) {
                t
            } else if at < t {
                at
            } else {
                first_shown(at, total, shown)
            }
        }
    }
}

/// How many list rows a box shows: fewer when the action bar sits under the list.
pub fn rows_shown(has_bar: bool) -> usize {
    match DOCK_ROWS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => if has_bar { ROWS_OVER_BAR } else { ROWS },
        rows => rows,
    }
}

/// The list as last painted: its tab, first row, rows in all and rows shown.
pub fn painted_list() -> Option<(usize, usize, usize, usize)> {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|h| h.list)
}

/// What lies under a point of the box (a click): a tab, a row of [`MenuView::rows`] (and
/// whether on its arrow that steps back), an answer to the reset question, a place on the
/// action bar, an entry (of [`BarMenu::lines`]) of the menu open, or anything else while a
/// menu is open (which only closes it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    More,
    Optimize,
    Expert,
    Search,
    Peek,
    Preset(usize),
    Tab(usize),
    /// A row: `back` on its left arrow, `tag` on the tags before its value.
    Row { row: usize, back: bool, tag: bool },
    Answer(bool),
    /// A key of the text box's keyboard.
    Key(usize),
    Bar(BarSpot),
    Entry(usize),
    OffMenu,
}

/// Where the parts of the box last painted are, in pixels of the output, and the output's
/// size: what a click is tested against ([`hit_at`]).
#[derive(Clone, Debug, Default, PartialEq)]
struct Hits {
    output: (u32, u32),
    /// The box's place in the output (its upper left corner), as the overlay puts a picture
    /// in the middle.
    at: (u32, u32),
    window:Option<[u32;4]>,
    shortcuts: Vec<(Hit, [u32; 4])>,
    tabs: Vec<(usize, [u32; 4])>,
    /// Each row: its rect, its left arrow's span and its tags' span (x, from the box's left).
    rows: Vec<(usize, [u32; 4], Option<(u32, u32)>, Option<(u32, u32)>)>,
    answers: Vec<(bool, [u32; 4])>,
    /// The text box's keys; while it is open nothing else takes a click.
    keys: Vec<(usize, [u32; 4])>,
    typing: bool,
    /// The list: its tab, first row, rows in all and rows shown ([`painted_list`]).
    list: (usize, usize, usize, usize),
    /// The action bar's places, the open menu's entries (by line) and the menu's panel.
    bar: Vec<(BarSpot, [u32; 4])>,
    entries: Vec<(usize, [u32; 4])>,
    menu: Option<[u32; 4]>,
}

static LAST: Mutex<Option<Hits>> = Mutex::new(None);

/// Keeps `hits` as the places clicks are tested against ([`hit_at`]).
fn keep_places(hits: Hits) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(hits);
}

fn inside(r: [u32; 4], (x, y): (u32, u32)) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// The size of the output the menu was last painted for: what the mouse's place in the window
/// is scaled to. None before the first painting.
pub fn painted_output() -> Option<(u32, u32)> {
    LAST.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|h| h.output)
}

/// What of the box last painted lies at `(x, y)` in the output's pixels.
pub fn hit_at(point: (u32, u32)) -> Option<Hit> {
    LAST.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()?
        .hit(point)
}

impl Hits {
    fn hit(&self, (x, y): (u32, u32)) -> Option<Hit> {
        let h = self;
        let Some(at) = x.checked_sub(h.at.0).zip(y.checked_sub(h.at.1)) else {
            return h.menu.map(|_| Hit::OffMenu);
        };
        if h.typing {
            return h.keys.iter().find(|(_, r)| inside(*r, at)).map(|(k, _)| Hit::Key(*k));
        }
        if let Some((yes, _)) = h.answers.iter().find(|(_, r)| inside(*r, at)) {
            return Some(Hit::Answer(*yes));
        }
        if !h.answers.is_empty() {
            // The question takes every click while it stands.
            return None;
        }
        // An open menu sits over the list and takes its clicks first; its trigger still
        // answers (a second click closes it, another trigger's opens that one instead), and
        // anywhere else only closes it.
        if let Some(menu) = h.menu {
            if let Some((line, _)) = h.entries.iter().find(|(_, r)| inside(*r, at)) {
                return Some(Hit::Entry(*line));
            }
            if inside(menu, at) {
                return None;
            }
            // The simple footer's triggers answer like the bar's.
            if let Some((hit, _)) = h.shortcuts.iter().find(|(hit, r)| matches!(hit, Hit::Bar(_)) && inside(*r, at)) {
                return Some(*hit);
            }
            return Some(h.bar.iter().find(|(_, r)| inside(*r, at)).map_or(Hit::OffMenu, |(spot, _)| Hit::Bar(*spot)));
        }
        if let Some((hit, _)) = h.shortcuts.iter().find(|(_, r)| inside(*r, at)) {
            return Some(*hit);
        }
        if let Some((spot, _)) = h.bar.iter().find(|(_, r)| inside(*r, at)) {
            return Some(Hit::Bar(*spot));
        }
        if let Some((tab, _)) = h.tabs.iter().find(|(_, r)| inside(*r, at)) {
            return Some(Hit::Tab(*tab));
        }
        let (row, _, back, tag) = h.rows.iter().find(|(_, r, _, _)| inside(*r, at))?;
        Some(Hit::Row {
            row: *row,
            back: back.is_some_and(|(l, r)| at.0 >= l && at.0 < r),
            tag: tag.is_some_and(|(l, r)| at.0 >= l && at.0 < r),
        })
    }
}

/// Forgets where the box was (it is closed): no click lands on it.
pub fn forget() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The colour of a value of `tone` in the live Carbon palette.
fn tone_colour(tone: Tone, pal: &CarbonColors) -> Rgb {
    match tone {
        Tone::On => pal.ok,
        Tone::Off => pal.muted,
        Tone::Choice => pal.accent_hi,
        Tone::Plain => pal.text,
    }
}

/// Returns true when a choice value reads like an ordered numeric step (slider-friendly).
fn looks_numeric(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    let first = trimmed.split_whitespace().next().unwrap_or("");
    let cleaned = first.trim_end_matches(['%', 'x', 'X', 's']);
    !cleaned.is_empty() && cleaned.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+'))
}

/// `text` broken into lines at most `room` pixels wide in `face`: its words, and each Chinese
/// character on its own (Chinese has no spaces between words).
fn wrapped(c: &mut Canvas, text: &str, face: Face, room: i32) -> Vec<String> {
    let wide = |ch: char| {
        ('\u{3000}'..='\u{9fff}').contains(&ch) || ('\u{ff00}'..='\u{ffef}').contains(&ch)
    };
    let mut pieces: Vec<(String, bool)> = Vec::new();
    for word in text.split_whitespace() {
        let mut spaced = true;
        let mut run = String::new();
        for ch in word.chars() {
            if wide(ch) {
                if !run.is_empty() {
                    pieces.push((std::mem::take(&mut run), spaced));
                    spaced = false;
                }
                pieces.push((ch.to_string(), spaced));
                spaced = false;
            } else {
                run.push(ch);
            }
        }
        if !run.is_empty() {
            pieces.push((run, spaced));
        }
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for (word, spaced) in pieces {
        let tried = match (line.is_empty(), spaced) {
            (true, _) => word.clone(),
            (false, true) => format!("{line} {word}"),
            (false, false) => format!("{line}{word}"),
        };
        if !line.is_empty() && c.text_width(&tried, face) > room {
            lines.push(std::mem::replace(&mut line, word));
        } else {
            line = tried;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// `text` as it is when it is at most `room` pixels wide in `face`, else cut short and ended
/// with "\u{2026}".
/// `text` split at a space into a first line that fits `room` (as many words as fit) and the
/// rest; a single word too long is cut where it fills the line.
fn two_lines(c: &mut Canvas, text: &str, face: Face, room: i32) -> (String, String) {
    let words: Vec<&str> = text.split(' ').collect();
    let mut first = String::new();
    for (n, word) in words.iter().enumerate() {
        let tried = if first.is_empty() { (*word).to_owned() } else { format!("{first} {word}") };
        if c.text_size(&tried, face).0 > room {
            if first.is_empty() {
                // At least one character, so that the rest gets shorter.
                let end = c.fitted(word, face, room).len().max(word.chars().next().map_or(0, char::len_utf8));
                return (word[..end].to_owned(), format!("{}{}", &word[end..], words[n + 1..].iter().map(|w| format!(" {w}")).collect::<String>()));
            }
            return (first, words[n..].join(" "));
        }
        first = tried;
    }
    (first, String::new())
}

fn cut(c: &mut Canvas, text: &str, face: Face, room: i32) -> String {
    if c.text_width(text, face) <= room {
        return text.to_owned();
    }
    let mark = c.text_width("\u{2026}", face);
    let mut keep = c.fitted(text, face, room - mark).trim_end();
    loop {
        let shown = format!("{keep}\u{2026}");
        if c.text_width(&shown, face) <= room {
            return shown;
        }
        match keep.char_indices().next_back() {
            Some((at, _)) => keep = keep[..at].trim_end(),
            None => return String::new(),
        }
    }
}

/// The action bar laid out: each place's left and right in units, the faces of its labels,
/// and the zip link's label as drawn.
struct BarPlaces {
    /// Each place: its left and right, and its line's top.
    spots: Vec<(BarSpot, f32, f32, f32)>,
    bold: Face,
    plain: Face,
    zip: String,
    /// The box's width (a menu stays inside it).
    box_w: f32,
}

impl BarPlaces {
    fn of(&self, spot: BarSpot) -> (f32, f32) {
        self.spots.iter().find(|s| s.0 == spot).map_or((0.0, 0.0), |s| (s.1, s.2))
    }

    /// The top of `spot`'s line.
    fn top_of(&self, spot: BarSpot) -> f32 {
        self.spots.iter().find(|s| s.0 == spot).map_or(BAR_TOP, |s| s.3)
    }
}

/// Lays `bar` out on one line under the list, at scale `k` with the text at `text` times its
/// size: the triggers from the left, the zip link, CLOSE and the save button from the
/// right. The bar never wraps (a second line ran into the foot and the NOW card), so a large
/// text or long words take a smaller face first, as the tabs do, and only past the smallest
/// is the zip link's label cut. Measured with `c`'s fonts only (any canvas will do).
fn place_bar(c: &mut Canvas, bar: &ActionBar, text: f32, k: f32, g: &Geo) -> BarPlaces {
    let left_pad = if g.dock { DOCK_CONTENT_LEFT } else { LIST_LEFT };
    let right_pad = if g.dock { DOCK_CONTENT_PAD_R } else { LIST_LEFT };
    let room = g.w - left_pad - right_pad;
    let mut size = if g.dock { 11.5 } else { 12.5 } * text.clamp(0.8, 1.45);
    loop {
        let face = |bold: bool| Face::ui(((size * k).round() as u32).max(8), bold);
        let (bold, plain) = (face(true), face(false));
        let mut wide = |text: &str, face: Face| c.text_width(text, face) as f32 / k;
        // A trigger: 12 left of its label, 10 right of the chevron, 7 between.
        let trigger = |label: f32| 12.0 + label + 7.0 + CHEVRON_W + 10.0;
        let mut widths: Vec<(BarSpot, f32)> = Vec::with_capacity(bar.menus.len() + 4);
        for (i, menu) in bar.menus.iter().enumerate() {
            let label = match &menu.prefix {
                Some(prefix) => wide(prefix, plain) + 4.0 + wide(&menu.label, bold),
                None => wide(&menu.label, bold),
            };
            widths.push((BarSpot::Menu(i), trigger(label)));
        }
        // The right group starts at the zip link.
        let zip_at = widths.len();
        widths.extend([
            (BarSpot::Zip, 14.0 + wide(&bar.zip, plain)),
            (BarSpot::Close, 20.0 + wide(&bar.close, bold)),
            (BarSpot::Save, 26.0 + wide(&bar.save, bold)),
            (BarSpot::SaveMore, 9.0 + CHEVRON_W + 11.0),
        ]);
        let gap = if g.dock { 6.0 } else { BAR_GAP };
        let gaps = (widths.len() - 2) as f32 * gap + SPLIT_GAP;
        let need = if g.dock {
            let left = widths[..zip_at].iter().map(|w| w.1).sum::<f32>() + zip_at.saturating_sub(1) as f32 * gap;
            let right = widths[zip_at..].iter().map(|w| w.1).sum::<f32>() + 2.0 * gap + SPLIT_GAP;
            left.max(right)
        } else {
            widths.iter().map(|w| w.1).sum::<f32>() + gaps
        };
        if need > room && size > 8.5 {
            size -= 0.5;
            continue;
        }
        let mut zip = bar.zip.clone();
        if need > room {
            let keep = widths[zip_at].1 - 14.0 - (need - room);
            zip = cut(c, &bar.zip, plain, (keep * k) as i32);
            widths[zip_at].1 = 14.0 + c.text_width(&zip, plain) as f32 / k;
        }
        let mut spots = Vec::with_capacity(widths.len());
        let mut x = left_pad;
        for &(spot, w) in &widths[..zip_at] {
            spots.push((spot, x, x + w, g.menus_top));
            x += w + gap;
        }
        let mut x = g.w - right_pad;
        for &(spot, w) in widths[zip_at..].iter().rev() {
            spots.push((spot, x - w, x, g.bar_top));
            x -= w + if spot == BarSpot::SaveMore { SPLIT_GAP } else { gap };
        }
        spots.sort_by(|a, b| a.3.total_cmp(&b.3).then(a.1.total_cmp(&b.1)));
        return BarPlaces { spots, bold, plain, zip, box_w: g.w };
    }
}

/// A solid triangle pointing up, `w` wide and `h` high, its middle at `(cx, cy)`; in pixels.
fn chevron_up(c: &mut Canvas, (cx, cy): (f32, f32), (w, h): (f32, f32), colour: Rgb) {
    let top = cy - h / 2.0;
    for py in top.floor() as i32..(top + h).ceil() as i32 {
        let (y0, y1) = ((py as f32).max(top), ((py + 1) as f32).min(top + h));
        let half = w / 2.0 * (((y0 + y1) / 2.0 - top) / h).clamp(0.0, 1.0);
        c.shade((cx - half, y0, cx + half, y1), colour, colour, 1.0, 1.0);
    }
}

/// A pill cut in two: rounded at the left end only (`left_end`) or the right only, the
/// colour running from `from` to `to` across it, over what is there by `alpha`; in pixels.
fn half_pill(c: &mut Canvas, (x0, y0, x1, y1): (f32, f32, f32, f32), left_end: bool, (from, to): (Rgb, Rgb), alpha: f32) {
    let r = (y1 - y0) / 2.0;
    let at = |x: f32| mix(from, to, (x - x0) / (x1 - x0).max(1.0));
    if left_end {
        c.round_rect((x0, y0, x0 + 2.0 * r, y1), r, from, at(x0 + 2.0 * r), alpha, None);
        c.shade((x0 + r, y0, x1, y1), at(x0 + r), to, alpha, alpha);
    } else {
        c.round_rect((x1 - 2.0 * r, y0, x1, y1), r, at(x1 - 2.0 * r), to, alpha, None);
        c.shade((x0, y0, x1 - r, y1), from, at(x1 - r), alpha, alpha);
    }
}

/// Paints the action bar where `places` put it, and keeps where its places are.
fn draw_bar(c: &mut Canvas, bar: &ActionBar, places: &BarPlaces, k: f32, pal: &CarbonColors, hits: &mut Hits) {
    let p = |x: f32| x * k;
    let open = bar.open.as_ref().map(|m| m.from);
    let lit = |spot: BarSpot| bar.focus == Some(spot) || open == Some(spot);
    let ink = |spot: BarSpot| if lit(spot) { pal.ink } else { pal.text };
    let rad = 6.0;
    let hair = p(1.0).max(1.0);
    for &(spot, x0, x1, y0) in &places.spots {
        let y1 = y0 + BAR_H;
        let mid = p(y0 + BAR_H / 2.0).round() as i32;
        hits.bar.push((spot, [p(x0).round() as u32, p(y0).round() as u32, p(x1).round() as u32, p(y1).round() as u32]));
        let rect = (p(x0), p(y0), p(x1), p(y1));
        match spot {
            BarSpot::Menu(i) => {
                let Some(menu) = bar.menus.get(i) else { continue };
                if lit(spot) {
                    c.round_rect(rect, p(rad), pal.text, pal.text, 0.98, None);
                } else {
                    c.round_rect(rect, p(rad), pal.surface, pal.surface, 0.92, None);
                    c.round_rect(rect, p(rad), pal.border_strong, pal.border_strong, 0.85, Some(hair));
                }
                let mut x = p(x0 + 12.0).round() as i32;
                if let Some(prefix) = &menu.prefix {
                    let prefix_ink = if lit(spot) { pal.muted } else { pal.text_sec };
                    x += c.text_mid(x, mid, prefix, places.plain, prefix_ink, false) + p(4.0).round() as i32;
                }
                c.text_mid(x, mid, &menu.label, places.bold, ink(spot), false);
                let cx = x1 - 10.0 - CHEVRON_W / 2.0;
                chevron_up(c, (p(cx), p(y0 + BAR_H / 2.0)), (p(CHEVRON_W), p(CHEVRON_H)), ink(spot));
            }
            BarSpot::Zip | BarSpot::Close => {
                let (label, face, pad) = if spot == BarSpot::Zip { (&places.zip, places.plain, 7.0) } else { (&bar.close, places.bold, 10.0) };
                if lit(spot) {
                    c.round_rect(rect, p(rad), pal.text, pal.text, 0.98, None);
                } else if spot == BarSpot::Close {
                    c.round_rect(rect, p(rad), pal.surface, pal.surface, 0.72, None);
                    c.round_rect(rect, p(rad), pal.border, pal.border, 0.85, Some(hair));
                }
                c.text_mid(p(x0 + pad).round() as i32, mid, label, face, if lit(spot) { pal.ink } else if spot == BarSpot::Zip { pal.text_sec } else { pal.text }, false);
            }
            BarSpot::Save | BarSpot::SaveMore => {
                let left_end = spot == BarSpot::Save;
                let fill = if lit(spot) { pal.text } else { pal.accent };
                let fg = if lit(spot) { pal.ink } else { pal.cta_ink };
                half_pill(c, rect, left_end, (fill, fill), 1.0);
                if spot == BarSpot::Save {
                    c.text_mid(p(x0 + 13.0).round() as i32, mid, &bar.save, places.bold, fg, false);
                } else {
                    let cx = x0 + 9.0 + CHEVRON_W / 2.0;
                    chevron_up(c, (p(cx), p(y0 + BAR_H / 2.0)), (p(CHEVRON_W), p(CHEVRON_H)), fg);
                }
            }
        }
    }
}

/// The open menu's panel in units (left, top, right, bottom) and where each of its lines
/// starts: over its trigger, left edges lined up (the save menu's right edge with the save
/// button's), `MENU_OFFSET` over the bar, as wide as its widest entry and at least its
/// `min_width`.
fn place_menu(c: &mut Canvas, menu: &BarMenu, places: &BarPlaces, faces: (Face, Face, Face), k: f32) -> ((f32, f32, f32, f32), Vec<f32>) {
    let (entry, hint, header) = faces;
    let least = menu.min_width;
    let mut wide = |text: &str, face: Face| c.text_width(text, face) as f32 / k;
    let mut inner = menu.header.as_deref().map_or(0.0, |h| 2.0 * ENTRY_PAD + wide(h, header));
    for line in &menu.lines {
        if let BarLine::Entry { label, hint: said, look } = line {
            let indent = if matches!(look, EntryLook::Radio(_) | EntryLook::UnderRadios) { DOT + DOT_GAP } else { 0.0 };
            let right = if said.is_empty() { 0.0 } else { 24.0 + wide(said, hint) };
            inner = inner.max(2.0 * ENTRY_PAD + indent + wide(label, entry) + right);
        }
    }
    let width = (inner + 2.0 * MENU_PAD).max(least).min(places.box_w - 16.0);
    let mut tops = Vec::with_capacity(menu.lines.len());
    let mut y = MENU_PAD + if menu.header.is_some() { HEADER_H } else { 0.0 };
    for line in &menu.lines {
        tops.push(y);
        y += if matches!(line, BarLine::Divider) { DIVIDER_H } else { ENTRY_H };
    }
    let height = y + MENU_PAD;
    let (tx0, tx1) = places.of(menu.from);
    let x0 = if menu.from == BarSpot::SaveMore { tx1 - width } else { tx0 };
    let x0 = x0.clamp(8.0, places.box_w - 8.0 - width);
    // Over the bar's top line (the column's menus' line).
    let bottom = places.spots.iter().map(|s| s.3).fold(places.top_of(menu.from), f32::min) - MENU_OFFSET;
    let top = bottom - height;
    (
        (x0, top, x0 + width, bottom),
        tops.into_iter().map(|t| top + t).collect(),
    )
}

/// A bar menu's faces at the text's scale: its entries, their hints and its header.
fn menu_faces(text: f32, k: f32) -> (Face, Face, Face) {
    let face = |size: f32| Face::ui(((size * text.clamp(0.8, 1.6) * k).round() as u32).max(8), false);
    (face(13.0), face(12.0), face(11.0))
}

/// Paints the open menu over everything under it, and keeps where its entries are.
fn draw_menu(c: &mut Canvas, menu: &BarMenu, places: &BarPlaces, text: f32, k: f32, pal: &CarbonColors, hits: &mut Hits) {
    let p = |x: f32| x * k;
    let (entry, hint, header) = menu_faces(text, k);
    let ((x0, y0, x1, y1), tops) = place_menu(c, menu, places, (entry, hint, header), k);
    let rect = |a: f32, b: f32, cc: f32, d: f32| [p(a).round() as u32, p(b).round() as u32, p(cc).round() as u32, p(d).round() as u32];
    hits.menu = Some(rect(x0, y0, x1, y1));
    c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(8.0), pal.surface, pal.surface, 1.0, None);
    c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(8.0), pal.border_strong, pal.border_strong, 0.95, Some(p(1.0).max(1.0)));
    if let Some(title) = &menu.header {
        let mid = p(y0 + MENU_PAD + 6.0 + (HEADER_H - 10.0) / 2.0).round() as i32;
        c.text_mid(p(x0 + MENU_PAD + ENTRY_PAD).round() as i32, mid, title, header, pal.muted, false);
    }
    let (ex0, ex1) = (x0 + MENU_PAD, x1 - MENU_PAD);
    for (n, (line, &top)) in menu.lines.iter().zip(&tops).enumerate() {
        let BarLine::Entry { label, hint: said, look } = line else {
            let y = p(top + 5.0);
            c.shade((p(ex0 + 6.0), y, p(ex1 - 6.0), y + p(1.0).max(1.0)), pal.border, pal.border, 0.9, 0.9);
            continue;
        };
        hits.entries.push((n, rect(ex0, top, ex1, top + ENTRY_H)));
        let mid = p(top + ENTRY_H / 2.0).round() as i32;
        let warn = *look == EntryLook::Warn;
        if menu.focus == Some(n) {
            let r = (p(ex0), p(top), p(ex1), p(top + ENTRY_H));
            if warn {
                c.round_rect(r, p(5.0), mix(pal.surface, pal.warn, 0.22), mix(pal.surface, pal.warn, 0.22), 1.0, None);
            } else {
                c.round_rect(r, p(5.0), pal.elevated, pal.elevated, 1.0, None);
                c.shade((p(ex0), p(top + 5.0), p(ex0 + 2.5), p(top + ENTRY_H - 5.0)), pal.accent, pal.accent, 1.0, 1.0);
            }
        }
        let mut x = ex0 + ENTRY_PAD;
        match look {
            EntryLook::Radio(on) => {
                if *on {
                    let cy = top + ENTRY_H / 2.0;
                    c.round_rect((p(x), p(cy - DOT / 2.0), p(x + DOT), p(cy + DOT / 2.0)), p(DOT / 2.0), pal.accent, pal.accent, 1.0, None);
                }
                x += DOT + DOT_GAP;
            }
            EntryLook::UnderRadios => x += DOT + DOT_GAP,
            EntryLook::Plain | EntryLook::Warn => {}
        }
        c.text_mid(p(x).round() as i32, mid, label, entry, if warn { pal.warn } else { pal.text }, false);
        if !said.is_empty() {
            c.text_mid(p(ex1 - ENTRY_PAD).round() as i32, mid, said, hint, pal.text_sec, true);
        }
    }
}

/// The box's picture for a picture `height` lines high: its size and the canvas.
#[allow(dead_code)]
fn render(v: &MenuView, height: u32) -> Option<(Canvas, Hits)> {
    render_in(v, height, height)
}

/// Renders the compact translucent Carbon Peek pill (`JINX · PEEK · Press P or Esc`).
fn render_peek(v: &MenuView, height: u32, pal: &CarbonColors) -> Option<(Canvas, Hits)> {
    let k = layout_scale(ui_scale(height.max(1))) as f32 / 117.0;
    let p = |x: f32| x * k;
    let width = p(PEEK_W).round().max(120.0) as u32;
    let box_h = p(PEEK_H).round().max(28.0) as u32;
    let mut c = Canvas::new(width, box_h)?;
    let (wf, hf) = (width as f32, box_h as f32);
    let r = hf * 0.5;
    c.clear(pal.bg_bot);
    c.shade((0.0, 0.0, wf, hf), pal.bg_top, pal.bg_bot, 1.0, 1.0);
    c.round_rect((0.5, 0.5, wf - 0.5, hf - 0.5), r, pal.border_strong, pal.border_strong, 0.95, Some(p(1.0).max(1.0)));

    let mid = (hf * 0.5).round() as i32;
    let dot_r = p(3.2).max(2.0);
    c.draw_circle_aa(p(16.0), hf * 0.5, dot_r, pal.accent, 1.0, None);

    let f_brand = Face::ui_display(((13.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    let f_tag = Face::carbon_mono(((10.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    let f_hint = Face::carbon_mono(((10.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);

    let mut x = p(26.0).round() as i32;
    x += c.text_mid(x, mid, "JINX", f_brand, pal.text, false);
    x += c.text_mid(x, mid, " · ", f_hint, pal.muted, false);
    x += c.text_mid(x, mid, "PEEK", f_tag, pal.accent_hi, false);
    c.text_mid(width as i32 - p(16.0).round() as i32, mid, "P / Esc", f_hint, pal.text_sec, true);
    let _ = x;

    let mut hits = Hits::default();
    hits.shortcuts.push((Hit::Peek, [0, 0, width, box_h]));
    Some((c, hits))
}

/// Draws the slim 56 px vertical icon rail for the docked Carbon side-drawer.
fn draw_rail(
    c: &mut Canvas,
    v: &MenuView,
    k: f32,
    box_h: u32,
    pal: &CarbonColors,
    hits: &mut Hits,
) {
    let p = |x: f32| x * k;
    let rail_w = p(RAIL_W).round();
    let dh = box_h as f32;
    // Darkened backing strip for the slim 56 px icon rail.
    c.fill_rect(0, 0, rail_w as u32, box_h, pal.rail_bg);
    c.fill_rect(rail_w as u32, 0, (rail_w + p(1.0).max(1.0)) as u32, box_h, pal.border);

    let top = p(10.0);
    let bot = dh - p(10.0);
    let count = v.tabs.len().max(1);
    let avail = (bot - top).max(p(120.0));
    let step_h = p(44.0).min(avail / count as f32);
    let btn_h = p(39.0).min((step_h - p(3.0)).max(p(24.0)));
    let btn_w = p(44.0).min((rail_w - p(8.0)).max(p(24.0)));
    let btn_x0 = (rail_w - btn_w) * 0.5;
    let icon_sz = if btn_h < p(32.0) { p(12.5) } else { p(15.0) };
    let show_micro = btn_h >= p(30.0);
    let f_micro = Face::ui(((8.5 * k).round() as u32).max(8), true);
    let searching = v.search.is_some();

    for (i, tname) in v.tabs.iter().enumerate() {
        let (icon, short_lbl) = tab_icon_meta(tname);
        let ry0 = top + i as f32 * step_h;
        let ry1 = ry0 + btn_h;
        let active = !searching && i == v.tab;
        let hov = v.hover_tab == Some(i);

        if active {
            c.round_rect((btn_x0, ry0, btn_x0 + btn_w, ry1), p(6.0), pal.elevated, pal.elevated, 0.96, None);
            c.round_rect((btn_x0, ry0, btn_x0 + btn_w, ry1), p(6.0), pal.border_strong, pal.border_strong, 0.85, Some(p(1.0).max(1.0)));
            c.round_rect((p(1.5), ry0 + p(6.0), p(4.5), ry1 - p(6.0)), p(1.5), pal.accent, pal.accent, 1.0, None);
        } else if hov {
            c.round_rect((btn_x0, ry0, btn_x0 + btn_w, ry1), p(6.0), pal.surface, pal.surface, 0.88, None);
        }

        let ic_col = if active { pal.accent_hi } else if hov { pal.text } else { pal.text_sec };
        let ic_y = if show_micro { ry0 + btn_h * 0.36 } else { (ry0 + ry1) * 0.5 };
        c.rail_icon(rail_w * 0.5, ic_y, icon_sz, icon, ic_col, if active { 1.0 } else { 0.85 });
        if show_micro {
            let lbl_col = if active { pal.text } else if hov { pal.text_sec } else { pal.muted };
            let fit = c.fitted(short_lbl, f_micro, (btn_w + p(4.0)) as i32);
            let tw = c.text_width(fit, f_micro);
            c.text_mid((rail_w * 0.5).round() as i32 - tw / 2, (ry1 - p(7.0)).round() as i32, fit, f_micro, lbl_col, false);
        }
        hits.tabs.push((
            i,
            [
                btn_x0.round().max(0.0) as u32,
                ry0.round().max(0.0) as u32,
                (btn_x0 + btn_w).round().max(0.0) as u32,
                ry1.round().max(0.0) as u32,
            ],
        ));
    }
}

/// Draws the docked Carbon precision header (brand, badge, live FPS/VRAM micro-badge,
/// Basic|Pro switch, Search input pill, and Peek button).
fn draw_dock_header(
    c: &mut Canvas,
    v: &MenuView,
    k: f32,
    w: f32,
    pal: &CarbonColors,
    hits: &mut Hits,
) {
    let p = |x: f32| x * k;
    let px = |x: f32| (x * k).round() as i32;
    let hair = p(1.0).max(1.0);
    let left = DOCK_CONTENT_LEFT;
    let right = w - DOCK_CONTENT_PAD_R;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        [p(x0).round().max(0.0) as u32, p(y0).round().max(0.0) as u32, p(x1).round().max(0.0) as u32, p(y1).round().max(0.0) as u32]
    };

    let f_brand = Face::ui_display(((15.0 * v.text.clamp(0.85, 1.25) * k).round() as u32).max(9), true);
    let f_badge = Face::carbon_mono(((9.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    let f_sub = Face::ui(((11.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);
    let f_mono = Face::carbon_mono(((10.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);

    // Row 1: 2.5px vertical accent pill + JINX + NATIVE badge + Basic|Pro segmented switch
    let hdr_mid = 22.0;
    c.round_rect((p(left), p(hdr_mid - 8.5), p(left + 3.0), p(hdr_mid + 8.5)), p(1.5), pal.accent, pal.accent, 1.0, None);
    let jx = px(left + 10.0);
    let jw = c.text_mid(jx, px(hdr_mid), "JINX", f_brand, pal.text, false);
    let bx0 = (jx + jw + px(7.0)) as f32;
    let bw = c.text_width("NATIVE", f_badge) as f32 + p(10.0);
    let by0 = p(hdr_mid - 8.0);
    let by1 = p(hdr_mid + 8.0);
    c.round_rect((bx0, by0, bx0 + bw, by1), p(4.0), mix(pal.well, pal.accent, 0.22), mix(pal.well, pal.accent, 0.22), 1.0, None);
    c.round_rect((bx0, by0, bx0 + bw, by1), p(4.0), pal.accent_dim, pal.accent_dim, 0.9, Some(hair));
    c.text_mid((bx0 + p(5.0)).round() as i32, px(hdr_mid), "NATIVE", f_badge, pal.accent_hi, false);

    // Basic | Pro segmented toggle on the right of the header.
    let seg_w = 96.0;
    let seg_h = 22.0;
    let sx0 = right - seg_w;
    let sy0 = hdr_mid - seg_h * 0.5;
    let seg_labels = ["Basic", "Pro"];
    let seg_face = Face::ui(((10.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    c.segmented_bar((p(sx0), p(sy0), p(right), p(sy0 + seg_h)), &seg_labels, Some(usize::from(v.expert)), seg_face, pal);
    if v.shortcut == Some(Hit::Expert) {
        c.round_rect((p(sx0 - 1.5), p(sy0 - 1.5), p(right + 1.5), p(sy0 + seg_h + 1.5)), p(6.0), pal.accent, pal.accent, 1.0, Some(hair));
    }
    hits.shortcuts.push((Hit::Expert, rect(sx0, sy0 - 2.0, right, sy0 + seg_h + 2.0)));

    // Row 2: version + compact live FPS/VRAM micro-badge strip
    let strip_y0 = 40.0;
    let strip_h = 20.0;
    let strip_mid = px(strip_y0 + strip_h * 0.5);
    if let Some(live) = &v.live {
        let mut badge = format!("{} FPS", live.figure);
        if !live.memory_line.is_empty() {
            let short_mem = live.memory_line.split('·').next().unwrap_or(&live.memory_line).trim();
            badge.push_str(&format!(" · {short_mem}"));
        }
        let bw_live = (c.text_width(&badge, f_mono) as f32 / k + 22.0).min(right - left - 60.0);
        c.round_rect((p(left), p(strip_y0), p(left + bw_live), p(strip_y0 + strip_h)), p(strip_h * 0.5), pal.well, pal.well, 0.94, None);
        c.round_rect((p(left), p(strip_y0), p(left + bw_live), p(strip_y0 + strip_h)), p(strip_h * 0.5), pal.border, pal.border, 0.9, Some(hair));
        let dot_col = if live.memory_full { pal.warn } else { pal.ok };
        c.draw_circle_aa(p(left + 9.0), p(strip_y0 + strip_h * 0.5), p(2.6).max(1.8), dot_col, 1.0, None);
        let fit = cut(c, &badge, f_mono, px(bw_live - 20.0));
        c.text_mid(px(left + 16.0), strip_mid, &fit, f_mono, pal.text, false);
        let ver_room = px(right - (left + bw_live + 8.0));
        if ver_room > px(40.0) {
            let build = cut(c, &v.build, f_mono, ver_room);
            c.text_mid(px(right), strip_mid, &build, f_mono, pal.muted, true);
        }
    } else {
        let active_tab = if v.search.is_some() {
            "SEARCH"
        } else {
            v.tabs.get(v.tab).map_or("SETTINGS", String::as_str)
        };
        c.text_mid(px(left), strip_mid, active_tab, f_badge, pal.accent_hi, false);
        let build = cut(c, &v.build, f_mono, px(right - left - 96.0));
        c.text_mid(px(right), strip_mid, &build, f_mono, pal.muted, true);
    }

    // Row 3: Search input pill + Peek (P) collapse button
    let tb_y0 = 68.0;
    let tb_h = 28.0;
    let peek_w = 60.0;
    let peek_x0 = right - peek_w;
    let search_x1 = peek_x0 - 6.0;
    let searching = v.search.is_some();

    c.round_rect((p(left), p(tb_y0), p(search_x1), p(tb_y0 + tb_h)), p(6.0), pal.well, pal.well, 0.96, None);
    let sbdr = if searching { pal.accent } else { pal.border };
    c.round_rect((p(left), p(tb_y0), p(search_x1), p(tb_y0 + tb_h)), p(6.0), sbdr, sbdr, 0.95, Some(hair));
    c.rail_icon(p(left + 13.0), p(tb_y0 + tb_h * 0.5), p(11.5), IconKind::Search, if searching { pal.accent_hi } else { pal.muted }, 0.95);
    let (said, ink) = match &v.search {
        Some(words) => (format!("{words}|"), pal.text),
        None => (v.search_hint.clone(), pal.muted),
    };
    let said = cut(c, &said, f_sub, px(search_x1 - left - 30.0));
    c.text_mid(px(left + 25.0), px(tb_y0 + tb_h * 0.5), &said, f_sub, ink, false);
    hits.shortcuts.push((Hit::Search, rect(left, tb_y0, search_x1, tb_y0 + tb_h)));

    c.round_rect((p(peek_x0), p(tb_y0), p(right), p(tb_y0 + tb_h)), p(6.0), pal.surface, pal.surface, 0.92, None);
    c.round_rect((p(peek_x0), p(tb_y0), p(right), p(tb_y0 + tb_h)), p(6.0), pal.border_strong, pal.border_strong, 0.9, Some(hair));
    c.rail_icon(p(peek_x0 + 13.0), p(tb_y0 + tb_h * 0.5), p(12.0), IconKind::Eye, pal.text_sec, 0.95);
    c.text_mid(px(peek_x0 + 23.0), px(tb_y0 + tb_h * 0.5), "Peek", f_sub, pal.text, false);
    hits.shortcuts.push((Hit::Peek, rect(peek_x0, tb_y0, right, tb_y0 + tb_h)));

    // Hairline divider separating chrome from row list.
    c.shade((p(left), p(104.0), p(right), p(104.0) + hair), pal.border, pal.border, 0.95, 0.95);
}

/// Draws the bottom 28 px monospace key-hint bar.
fn draw_hint_bar(c: &mut Canvas, v: &MenuView, x0: f32, x1: f32, y0: f32, y1: f32, k: f32, pal: &CarbonColors, hits: &mut Hits) {
    let p = |x: f32| x * k;
    let px = |x: f32| (x * k).round() as i32;
    let hair = p(1.0).max(1.0);
    c.shade((p(x0), p(y0), p(x1), p(y0) + hair), pal.border, pal.border, 0.9, 0.9);
    let mid = px((y0 + y1) * 0.5);
    let f_hint = Face::carbon_mono(((9.6 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);
    let f_link = Face::ui(((10.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    let link_label = format!("{} {}", v.tools_key, v.tools_label);
    let link_w = c.text_mid(px(x1 - 2.0), mid, &link_label, f_link, pal.accent_hi, true);
    let link_hit = if v.tools_label == "Tools" { Hit::More } else { Hit::Expert };
    hits.shortcuts.push((
        link_hit,
        [
            (px(x1 - 6.0) - link_w).max(0) as u32,
            p(y0).round().max(0.0) as u32,
            p(x1).round().max(0.0) as u32,
            p(y1).round().max(0.0) as u32,
        ],
    ));
    let hint_text = if v.dock_right || (x1 - x0) < 600.0 {
        "\u{2191}\u{2193} Nav \u{00b7} \u{2190}\u{2192} Adjust \u{00b7} Enter \u{00b7} P Peek \u{00b7} Esc"
    } else {
        &v.hint
    };
    let room = px(x1 - x0 - 16.0) - link_w;
    let shown = cut(c, hint_text, f_hint, room.max(20));
    c.text_mid(px(x0 + 2.0), mid, &shown, f_hint, pal.muted, false);
}

/// Draws the right-aligned Carbon control for a setting row and returns `(value_left_px, back_span)`.
#[allow(clippy::too_many_arguments)]
fn draw_setting_control(
    c: &mut Canvas,
    v: &MenuView,
    value: &str,
    tone: Tone,
    toggle: Option<bool>,
    place: Option<(usize, usize)>,
    kind: RowKind,
    picked: bool,
    dim: bool,
    dock: bool,
    right: f32,
    top: f32,
    row_h: f32,
    k: f32,
    pal: &CarbonColors,
) -> (i32, Option<(u32, u32)>) {
    let p = |x: f32| x * k;
    let px = |x: f32| (x * k).round() as i32;
    let mid = px(top + row_h * 0.5);
    let hair = p(1.0).max(1.0);
    let f_val = Face::ui(((if dock { 12.5 } else { 15.0 } * v.text.clamp(0.85, 1.4) * k).round() as u32).max(8), picked);
    let f_mono = Face::carbon_mono(((if dock { 10.5 } else { 12.0 } * v.text.clamp(0.85, 1.3) * k).round() as u32).max(8), false);
    let colour = if dim { pal.muted } else if picked && toggle.is_none() { pal.accent_hi } else { tone_colour(tone, pal) };

    if let Some(on) = toggle {
        let sw = 38.0;
        let sh = 20.0;
        let sx0 = right - sw;
        let sy0 = top + (row_h - sh) * 0.5;
        c.pill_switch((p(sx0), p(sy0), p(right), p(sy0 + sh)), on, picked && !dim, pal);
        let tw = c.text_mid(px(sx0 - 10.0), mid, value, f_mono, if dim { pal.muted } else if on { pal.ok } else { pal.muted }, true);
        return (px(sx0 - 10.0) - tw, None);
    }

    if kind == RowKind::Action {
        let word_face = Face::ui(((11.5 * v.text.clamp(0.85, 1.3) * k).round() as u32).max(8), true);
        let tw = c.text_size(value, word_face).0 as f32 / k + 22.0;
        let (x0, x1) = (right - tw, right);
        let (t0, t1) = (top + row_h * 0.5 - 12.0, top + row_h * 0.5 + 12.0);
        if picked && !dim {
            c.round_rect((p(x0), p(t0), p(x1), p(t1)), p(6.0), pal.text, pal.text, 1.0, None);
        } else {
            c.round_rect((p(x0), p(t0), p(x1), p(t1)), p(6.0), pal.surface, pal.surface, 0.9, None);
            c.round_rect((p(x0), p(t0), p(x1), p(t1)), p(6.0), pal.border_strong, pal.border_strong, 0.9, Some(hair));
        }
        let fg = if dim { pal.muted } else if picked { pal.ink } else { pal.text };
        c.text_mid(px(x1 - 11.0), mid, value, word_face, fg, true);
        return (px(x0), None);
    }

    // Active row with 2..=4 compact options -> recessed Carbon segmented bar!
    if picked && !dim && v.choosing.is_none() && (2..=4).contains(&v.values.len()) {
        let labels: Vec<&str> = v.values.iter().map(|(l, _)| l.as_str()).collect();
        let active_idx = v.values.iter().position(|(_, on)| *on);
        let seg_face = Face::ui(((10.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
        let needed_w = labels.iter().map(|l| c.text_width(l, seg_face) as f32 / k + 12.0).sum::<f32>() + 8.0;
        let max_seg_w = if dock { 220.0 } else { 320.0 };
        if needed_w <= max_seg_w {
            let sw = needed_w.max(96.0);
            let sh = 24.0;
            let sx0 = right - sw;
            let sy0 = top + (row_h - sh) * 0.5;
            c.segmented_bar((p(sx0), p(sy0), p(right), p(sy0 + sh)), &labels, active_idx, seg_face, pal);
            return (px(sx0), Some((p(sx0) as u32, p(sx0 + sw * 0.5) as u32)));
        }
    }

    // Numeric / ordered multi-choice with >= 5 steps -> sleek precision slider!
    if let Some((at, of)) = place && of >= 5 && looks_numeric(value) && !dim {
        let sl_w = if dock { 170.0 } else { 220.0 };
        let sh = 24.0;
        let sx0 = right - sl_w;
        let sy0 = top + (row_h - sh) * 0.5;
        let frac = (at.saturating_sub(1)) as f32 / (of.saturating_sub(1).max(1)) as f32;
        let disp = cut(c, value, f_mono, px(64.0));
        c.slider_bar((p(sx0), p(sy0), p(right), p(sy0 + sh)), frac, &disp, picked, f_mono, pal);
        return (px(sx0), Some((p(sx0) as u32, p(sx0 + sl_w * 0.48) as u32)));
    }

    // Default: crisp Carbon `< value >` pill stepper with compact monospace index.
    let chev_w = 18.0;
    c.text_mid(px(right), mid, ">", f_mono, if picked { pal.accent_hi } else { pal.muted }, true);
    c.text_mid(px(right - chev_w), mid, "<", f_mono, if picked { pal.accent_hi } else { pal.muted }, true);
    let back = Some(((p(right - chev_w - 14.0)) as u32, (p(right - 10.0)) as u32));
    let mut end = px(right - chev_w - 16.0);
    if let Some((at, of)) = place {
        let count = format!("{at}/{of}");
        end -= c.text_mid(end, mid, &count, f_mono, if picked { pal.text_sec } else { pal.muted }, true) + px(8.0);
    }
    let shown = cut(c, value, f_val, px(if dock { 168.0 } else if v.expert { 280.0 } else { 340.0 }));
    let val_left = end - c.text_mid(end, mid, &shown, f_val, colour, true);
    (val_left, back)
}

/// Draws the compact inline active-row detail strip in docked mode (no separate inspector box).
fn draw_dock_detail_strip(
    c: &mut Canvas,
    v: &MenuView,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    k: f32,
    pal: &CarbonColors,
) {
    let p = |x: f32| x * k;
    let px = |x: f32| (x * k).round() as i32;
    let hair = p(1.0).max(1.0);
    if bottom - top < 28.0 {
        return;
    }

    c.round_rect((p(left), p(top), p(right), p(bottom)), p(6.0), pal.surface, pal.surface, 0.94, None);
    let bdr = if v.choosing.is_some() { pal.accent } else { pal.border };
    c.round_rect((p(left), p(top), p(right), p(bottom)), p(6.0), bdr, bdr, 0.92, Some(hair));
    c.round_rect((p(left), p(top + 6.0), p(left + 2.5), p(bottom - 6.0)), p(1.2), pal.accent, pal.accent, 0.95, None);

    let inner_l = px(left + 11.0);
    let inner_r = px(right - 10.0);
    let inner_w = (inner_r - inner_l).max(40);
    let f_title = Face::ui(((11.5 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
    let f_body = Face::ui(((11.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);
    let f_mono = Face::carbon_mono(((9.8 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), false);

    // If user opened Enter choice picker, show values cleanly inside the strip.
    if let Some(choosing) = v.choosing && v.values.len() >= 2 {
        let mut cy = px(top + 7.0);
        let head = cut(c, &v.about_title, f_title, inner_w);
        c.text_mid(inner_l, cy + px(7.0), &head, f_title, pal.accent_hi, false);
        cy += px(18.0);
        let step = (c.text_size("Hg", f_body).1 + px(4.0)).max(px(16.0));
        let fit = (((px(bottom - 6.0) - cy) / step).max(1) as usize).min(v.values.len());
        let first = choosing.saturating_sub(fit / 2).min(v.values.len() - fit);
        for (n, (label, is_cur)) in v.values[first..first + fit].iter().enumerate() {
            let idx = first + n;
            let row_y = cy + n as i32 * step;
            let active = idx == choosing;
            if active {
                c.round_rect((inner_l as f32 - p(4.0), row_y as f32, inner_r as f32 + p(2.0), (row_y + step - px(1.0)) as f32), p(4.0), pal.elevated, pal.elevated, 1.0, None);
            }
            let dot = if *is_cur { pal.accent } else { pal.muted };
            if *is_cur || active {
                c.draw_circle_aa(inner_l as f32 + p(3.0), (row_y + step / 2) as f32, p(2.2), dot, 1.0, None);
            }
            let shown = cut(c, label, f_body, inner_w - px(14.0));
            c.text_mid(inner_l + px(11.0), row_y + step / 2, &shown, if active || *is_cur { f_title } else { f_body }, if active { pal.text } else if *is_cur { pal.accent_hi } else { pal.text_sec }, false);
        }
        return;
    }

    let mut cy = px(top + 11.0);
    let title = cut(c, &v.about_title, f_title, inner_w - px(70.0));
    let tw = c.text_mid(inner_l, cy, &title, f_title, pal.text, false);
    if let Some(waiting) = &v.waiting && !waiting.rows.is_empty() {
        let wtag = format!("{} ({})", waiting.title, waiting.rows.len());
        let room = (inner_r - (inner_l + tw + px(8.0))).max(24);
        let fit = cut(c, &wtag, f_mono, room);
        c.text_mid(inner_r, cy, &fit, f_mono, pal.warn, true);
    }
    cy += px(13.0);

    let max_y = px(bottom - 14.0);
    for line in wrapped(c, &v.about, f_body, inner_w).into_iter().take(2) {
        let lh = c.text_size(&line, f_body).1;
        if cy + lh > max_y + px(8.0) {
            break;
        }
        c.text_mid(inner_l, cy + lh / 2, &line, f_body, pal.text_sec, false);
        cy += lh + px(2.0);
    }

    // Compact bottom status/note line inside strip.
    let status = if !v.note.is_empty() {
        Some((v.note.as_str(), pal.warn))
    } else {
        v.notes.first().map(|n| (n.split('\t').next().unwrap_or(n), pal.accent_hi))
    };
    if let Some((msg, col)) = status && !msg.trim().is_empty() {
        let fit = cut(c, msg.trim(), f_mono, inner_w);
        c.text_mid(inner_l, px(bottom - 10.0), &fit, f_mono, col, false);
    }
}

/// [`render`] on an output `out_h` pixels high (the docked side-drawer takes its whole height).
fn render_in(v: &MenuView, height: u32, out_h: u32) -> Option<(Canvas, Hits)> {
    let pal = carbon();
    if v.preview {
        return render_peek(v, height, &pal);
    }

    let (k, width, box_h) = layout(height);
    let g = if v.dock { Geo::docked(out_h as f32 / k) } else { Geo::boxed() };
    DOCK_ROWS.store(if g.dock { g.rows } else { 0 }, std::sync::atomic::Ordering::Relaxed);
    let (width, box_h) = if g.dock { ((g.w * k).round() as u32, out_h.max(1)) } else { (width, box_h) };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        [
            (x0 * k).round().max(0.0) as u32,
            (y0 * k).round().max(0.0) as u32,
            (x1 * k).round().max(0.0) as u32,
            (y1 * k).round().max(0.0) as u32,
        ]
    };
    let p = |x: f32| x * k;
    let px = |x: f32| (x * k).round() as i32;
    let font = |size: f32, bold: bool| {
        Face::ui(((size * v.text.clamp(0.8, 1.6) * k).round() as u32).max(8), bold)
    };
    let f_mono = Face::carbon_mono(((10.5 * v.text.clamp(0.85, 1.3) * k).round() as u32).max(8), false);
    let mut c = Canvas::new(width, box_h)?;
    let mut hits = Hits::default();
    let (w, h) = (g.w, g.h);
    let hair = p(1.0).max(1.0);
    let pct = ui_scale(height.max(1));
    let list_left = if g.dock { DOCK_CONTENT_LEFT } else { LIST_LEFT };
    let row_h = if g.dock { DOCK_ROW_H } else { ROW_H };
    let content_right = if g.dock { w - DOCK_CONTENT_PAD_R } else { w - LIST_LEFT };

    // Translucent Carbon obsidian backdrop gradient.
    c.clear(pal.bg_top);
    c.shade((0.0, 0.0, p(w), p(h)), pal.bg_top, pal.bg_bot, 1.0, 1.0);
    if g.dock {
        draw_rail(&mut c, v, k, box_h, &pal, &mut hits);
        // Crisp 1 px specular inner hairline along the game-facing edge.
        let spec_x = if v.dock_right { 0.0 } else { width as f32 - hair };
        c.shade((spec_x, 0.0, spec_x + hair, box_h as f32), pal.white, pal.white, 0.14, 0.14);
        draw_dock_header(&mut c, v, k, w, &pal, &mut hits);
    } else {
        c.stroke_border(border(pct), box_h, pal.border);
        // Thin 2 px surgical accent hairline on top (no Darner gradient / wings).
        c.shade((0.0, 0.0, p(w), p(2.0).max(2.0)), pal.accent, pal.accent_hi, 1.0, 1.0);
        // Sharp JINX precision header for centered box fallback.
        let f_brand = Face::ui_display(((22.0 * v.text.clamp(0.85, 1.25) * k).round() as u32).max(10), true);
        let f_badge = Face::carbon_mono(((10.0 * v.text.clamp(0.85, 1.2) * k).round() as u32).max(8), true);
        c.round_rect((p(24.0), p(26.0), p(27.5), p(52.0)), p(1.8), pal.accent, pal.accent, 1.0, None);
        let jw = c.text_mid(px(38.0), px(39.0), "JINX", f_brand, pal.text, false);
        let bx0 = (px(38.0) + jw + px(10.0)) as f32;
        let bw = c.text_width("NATIVE", f_badge) as f32 + p(12.0);
        c.round_rect((bx0, p(31.0), bx0 + bw, p(47.0)), p(4.0), mix(pal.well, pal.accent, 0.22), mix(pal.well, pal.accent, 0.22), 1.0, None);
        c.round_rect((bx0, p(31.0), bx0 + bw, p(47.0)), p(4.0), pal.accent_dim, pal.accent_dim, 0.9, Some(hair));
        c.text_mid((bx0 + p(6.0)).round() as i32, px(39.0), "NATIVE", f_badge, pal.accent_hi, false);
        let build = cut(&mut c, &v.build, f_mono, px(260.0));
        c.text_mid(px(38.0), px(58.0), &build, f_mono, pal.muted, false);

        // Search box pill
        let sx0 = bx0 + bw + p(20.0);
        let sx1 = sx0 + p(250.0);
        let (sy0, sy1) = (p(26.0), p(54.0));
        let searching = v.search.is_some();
        c.round_rect((sx0, sy0, sx1, sy1), p(6.0), pal.well, pal.well, 0.96, None);
        let sbdr = if searching { pal.accent } else { pal.border };
        c.round_rect((sx0, sy0, sx1, sy1), p(6.0), sbdr, sbdr, 0.95, Some(hair));
        c.rail_icon(sx0 + p(13.0), (sy0 + sy1) * 0.5, p(12.0), IconKind::Search, if searching { pal.accent_hi } else { pal.muted }, 0.95);
        let (said, ink) = match &v.search {
            Some(words) => (format!("{words}|"), pal.text),
            None => (v.search_hint.clone(), pal.muted),
        };
        let said = cut(&mut c, &said, font(13.0, false), (sx1 - sx0 - p(34.0)) as i32);
        c.text_mid((sx0 + p(26.0)).round() as i32, ((sy0 + sy1) * 0.5).round() as i32, &said, font(13.0, false), ink, false);
        hits.shortcuts.push((Hit::Search, [sx0 as u32, sy0 as u32, sx1 as u32, sy1 as u32]));

        // Basic | Pro segmented toggle + Peek button on top right.
        let seg_w = 108.0;
        let seg_x0 = w - 24.0 - seg_w;
        let peek_x1 = seg_x0 - 8.0;
        let peek_x0 = peek_x1 - 68.0;
        c.round_rect((p(peek_x0), p(26.0), p(peek_x1), p(54.0)), p(6.0), pal.surface, pal.surface, 0.92, None);
        c.round_rect((p(peek_x0), p(26.0), p(peek_x1), p(54.0)), p(6.0), pal.border_strong, pal.border_strong, 0.9, Some(hair));
        c.rail_icon(p(peek_x0 + 15.0), p(40.0), p(12.5), IconKind::Eye, pal.text_sec, 0.95);
        c.text_mid(px(peek_x0 + 26.0), px(40.0), "Peek", font(12.5, false), pal.text, false);
        hits.shortcuts.push((Hit::Peek, rect(peek_x0, 26.0, peek_x1, 54.0)));

        let seg_face = font(12.0, true);
        c.segmented_bar((p(seg_x0), p(26.0), p(w - 24.0), p(54.0)), &["Basic", "Pro"], Some(usize::from(v.expert)), seg_face, &pal);
        if v.shortcut == Some(Hit::Expert) {
            c.round_rect((p(seg_x0 - 1.5), p(24.5), p(w - 22.5), p(55.5)), p(6.0), pal.accent, pal.accent, 1.0, Some(hair));
        }
        hits.shortcuts.push((Hit::Expert, rect(seg_x0, 24.0, w - 24.0, 56.0)));

        // Horizontal Carbon tab strip with Q / E keycaps.
        let (tab_top, tab_bottom) = (78.0, 112.0);
        let tab_mid = px((tab_top + tab_bottom) * 0.5);
        let n = v.tabs.len().max(1);
        let key_face = Face::carbon_mono(((11.0 * k).round() as u32).max(8), true);
        for (x0, key, to) in [
            (24.0, v.prev_key.as_str(), (v.tab.min(n - 1) + n - 1) % n),
            (w - 54.0, v.next_key.as_str(), (v.tab.min(n - 1) + 1) % n),
        ] {
            hits.tabs.push((to, rect(x0, tab_top, x0 + 30.0, tab_bottom)));
            c.round_rect((p(x0), p(tab_top + 6.0), p(x0 + 30.0), p(tab_bottom - 6.0)), p(5.0), pal.well, pal.well, 0.95, None);
            c.round_rect((p(x0), p(tab_top + 6.0), p(x0 + 30.0), p(tab_bottom - 6.0)), p(5.0), pal.border_strong, pal.border_strong, 0.9, Some(hair));
            let kw = c.text_size(key, key_face).0;
            c.text_mid(px(x0 + 15.0) - kw / 2, tab_mid, key, key_face, pal.text_sec, false);
        }
        let (first, last) = (64.0, w - 64.0);
        let icon = if n <= 7 { 20.0 } else { 0.0 };
        let tab_margin = 16.0 + icon;
        let mut size: f32 = if n > 10 { 12.0 } else { 15.0 };
        let (face, mut widths) = loop {
            let face = font(size, true);
            let widths: Vec<f32> = v.tabs.iter().map(|t| c.text_size(t, face).0 as f32 / k + tab_margin).collect();
            if widths.iter().sum::<f32>() <= last - first || size <= 10.0 {
                break (face, widths);
            }
            size -= 0.5;
        };
        let total_w: f32 = widths.iter().sum();
        if total_w <= last - first {
            let more = (last - first - total_w) / n as f32;
            widths.iter_mut().for_each(|w| *w += more);
        } else {
            widths.iter_mut().for_each(|w| *w *= (last - first) / total_w);
        }
        let mut x = first;
        for (i, name) in v.tabs.iter().enumerate() {
            let (x0, x1) = (x, x + widths[i]);
            x = x1;
            hits.tabs.push((i, rect(x0, tab_top, x1, tab_bottom)));
            let active = i == v.tab;
            let hov = v.hover_tab == Some(i);
            let label = cut(&mut c, name, face, px(x1 - x0 - 8.0 - icon));
            let tw = c.text_size(&label, face).0;
            let centre = px((x0 + x1 + icon) * 0.5) - tw / 2;
            if active {
                c.round_rect((p(x0 + 2.0), p(tab_top + 2.0), p(x1 - 2.0), p(tab_bottom - 2.0)), p(6.0), pal.elevated, pal.elevated, 0.96, None);
                c.round_rect((p(x0 + 10.0), p(tab_bottom - 2.5), p(x1 - 10.0), p(tab_bottom)), p(1.2), pal.accent, pal.accent, 1.0, None);
            } else if hov {
                c.round_rect((p(x0 + 2.0), p(tab_top + 2.0), p(x1 - 2.0), p(tab_bottom - 2.0)), p(6.0), pal.surface, pal.surface, 0.8, None);
            }
            if icon > 0.0 {
                let (ik, _) = tab_icon_meta(name);
                c.rail_icon(centre as f32 - p(13.0), tab_mid as f32, p(13.0), ik, if active { pal.accent_hi } else { pal.text_sec }, 0.95);
            }
            c.text_mid(centre, tab_mid, &label, face, if active { pal.text } else if hov { pal.text } else { pal.text_sec }, false);
        }
        c.shade((p(LIST_LEFT), p(122.0), p(w - LIST_LEFT), p(122.0) + hair), pal.border, pal.border, 0.9, 0.9);
    }

    // The list of rows (and QUICK cards if any).
    let listed: Vec<usize> = (0..v.rows.len()).collect();
    let shown = if v.bar.is_some() { g.rows_over_bar } else { g.rows };
    let cards: Vec<usize> = listed
        .iter()
        .copied()
        .filter(|&i| matches!(v.rows[i], MenuRow::Setting { .. }))
        .take(v.quick)
        .collect();
    let last_card = cards.last().copied();
    let listed: Vec<usize> = listed
        .into_iter()
        .filter(|&i| !cards.contains(&i) && !(last_card.is_some_and(|c| i < c) && matches!(v.rows[i], MenuRow::Heading(_))))
        .collect();
    let compact_cards = cards.len() > 6;
    let card_h: f32 = if compact_cards { 78.0 } else { 96.0 };
    const CARD_GAP: f32 = 8.0;
    let card_lines = cards.len().div_ceil(3);
    let cards_h = card_lines as f32 * (card_h + CARD_GAP);
    let list_top_at = g.list_top + cards_h;
    let shown = if cards.is_empty() {
        shown
    } else {
        shown.saturating_sub((cards_h / row_h).ceil() as usize).max(1)
    };

    for (n, &i) in cards.iter().enumerate() {
        let MenuRow::Setting { label, value, tone, toggle, tags, dim, .. } = &v.rows[i] else {
            continue;
        };
        let cw = (g.list_right - list_left - 2.0 * CARD_GAP) / 3.0;
        let x0 = list_left + (n % 3) as f32 * (cw + CARD_GAP);
        let y0 = g.list_top + (n / 3) as f32 * (card_h + CARD_GAP);
        let (x1, y1) = (x0 + cw, y0 + card_h);
        let picked = v.picked == i;
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(6.0), if picked { pal.elevated } else { pal.surface }, if picked { pal.elevated } else { pal.surface }, 0.96, None);
        if picked {
            c.round_rect((p(x0), p(y0 + 5.0), p(x0 + 3.0), p(y1 - 5.0)), p(1.5), pal.accent, pal.accent, 1.0, None);
        }
        let bdr = if picked { pal.accent } else { pal.border };
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(6.0), bdr, bdr, 0.95, Some(hair));
        let small = font(11.5, false);
        let name = cut(&mut c, label, small, px(cw - 24.0));
        c.text_mid(px(x0 + 12.0), px(y0 + 18.0), &name, small, if *dim { pal.muted } else { pal.text_sec }, false);
        let colour = if *dim { pal.muted } else { tone_colour(*tone, &pal) };
        let shown_value = match toggle {
            Some(_) => value.clone(),
            None if picked && v.editing => format!("< {value} >"),
            None => value.clone(),
        };
        let room = px(cw - 24.0);
        let one = [19.0, 17.0, 15.0].into_iter().map(|s| font(s, true)).find(|&f| c.text_size(&shown_value, f).0 <= room);
        match one {
            Some(face) => {
                c.text_mid(px(x0 + 12.0), px(y0 + if compact_cards { 46.0 } else { 50.0 }), &shown_value, face, colour, false);
            }
            None => {
                let face = font(14.5, true);
                let (first, second) = two_lines(&mut c, &shown_value, face, room);
                c.text_mid(px(x0 + 12.0), px(y0 + 40.0), &first, face, colour, false);
                let second = cut(&mut c, &second, face, room);
                c.text_mid(px(x0 + 12.0), px(y0 + 58.0), &second, face, colour, false);
            }
        }
        let mut tx = px(x0 + 12.0);
        let tag_face = font(10.0, true);
        for (word, mark) in tags.iter().take(2) {
            let tw = c.text_size(word, tag_face).0 + px(12.0);
            if tx + tw > px(x1 - 8.0) {
                break;
            }
            let (ty0, ty1) = (px(y0 + card_h - 22.0), px(y0 + card_h - 6.0));
            let mc = mark_colour(*mark, &pal);
            c.round_rect((tx as f32, ty0 as f32, (tx + tw) as f32, ty1 as f32), p(3.0), mc, mc, 0.85, Some(hair));
            c.text_mid(tx + px(6.0), (ty0 + ty1) / 2, word, tag_face, mc, false);
            tx += tw + px(5.0);
        }
        hits.rows.push((i, rect(x0, y0, x1, y1), None, None));
    }

    let total = listed.len();
    let picked_at = listed.iter().position(|&i| i == v.picked);
    let top_row = list_top(v.top, picked_at, total, shown);
    hits.list = (v.tab, top_row, total, shown);
    for (slot, (i, row)) in listed
        .iter()
        .map(|&i| (i, &v.rows[i]))
        .skip(top_row)
        .take(shown)
        .enumerate()
    {
        let top = list_top_at + slot as f32 * row_h;
        let mid = px(top + row_h * 0.5);
        let picked = v.picked == i;
        let (label, value, tone, toggle, place, pending, dim, tags, kind) = match row {
            MenuRow::Heading(name) => {
                let primary = i == 0 && v.presets.is_some();
                if primary {
                    let focused = v.shortcut == Some(Hit::Optimize);
                    let bw = if g.dock { 126.0 } else { 154.0 };
                    let x = g.list_right - bw;
                    c.round_rect(
                        (p(x), p(top + 5.0), p(g.list_right), p(top + row_h - 5.0)),
                        p(5.0),
                        if focused { pal.text } else { pal.accent },
                        if focused { pal.text } else { pal.accent },
                        1.0,
                        None,
                    );
                    let face = font(if g.dock { 11.5 } else { 13.0 }, true);
                    let label = cut(&mut c, &v.optimize_label, face, px(bw - 14.0));
                    let left = px(x + bw * 0.5) - c.text_size(&label, face).0 / 2;
                    c.text_mid(left, mid, &label, face, if focused { pal.ink } else { pal.cta_ink }, false);
                    hits.shortcuts.push((Hit::Optimize, rect(x, top, g.list_right, top + row_h)));
                }
                let face = font(if primary { if g.dock { 15.0 } else { 18.0 } } else { 11.0 }, true);
                c.text_mid(
                    px(list_left + 8.0),
                    px(top + row_h * 0.5 + 4.0),
                    name,
                    face,
                    if primary { pal.text } else { pal.muted },
                    false,
                );
                c.shade((p(list_left), p(top + row_h) - hair, p(g.list_right), p(top + row_h)), pal.accent_dim, pal.border, 0.55, 0.9);
                continue;
            }
            MenuRow::Setting { label, value, tone, toggle, place, pending, dim, tags, kind } => {
                (label, value, *tone, *toggle, *place, *pending, *dim, tags, *kind)
            }
        };

        // QUICK presets segmented bar
        if i == 1 && let Some((selected, names)) = &v.presets && !names.is_empty() {
            let face = font(if g.dock { 10.5 } else { 12.0 }, true);
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let segs = c.segmented_bar((p(list_left), p(top + 4.0), p(g.list_right), p(top + row_h - 4.0)), &labels, Some(*selected), face, &pal);
            for (index, (sx0, _, sx1, _)) in segs.into_iter().enumerate() {
                hits.shortcuts.push((Hit::Preset(index), [sx0.round().max(0.0) as u32, p(top).round().max(0.0) as u32, sx1.round().max(0.0) as u32, p(top + row_h).round().max(0.0) as u32]));
            }
            if picked {
                c.round_rect((p(list_left - 1.0), p(top + 3.0), p(g.list_right + 1.0), p(top + row_h - 3.0)), p(6.0), pal.accent, pal.accent, 0.9, Some(hair));
            }
            continue;
        }

        if picked {
            c.round_rect((p(list_left), p(top + 1.5), p(g.list_right), p(top + row_h - 1.5)), p(5.0), pal.elevated, pal.elevated, 0.96, None);
            c.round_rect((p(list_left), p(top + 5.0), p(list_left + 3.0), p(top + row_h - 5.0)), p(1.5), pal.accent, pal.accent, 1.0, None);
        } else {
            c.shade((p(list_left), p(top + row_h) - hair, p(g.list_right), p(top + row_h)), pal.border, pal.border, 0.72, 0.72);
        }

        let label_x = px(list_left + 11.0);
        let right = g.list_right - 10.0;
        let (mut value_left, back) = draw_setting_control(
            &mut c, v, value, tone, toggle, place, kind, picked, dim, g.dock, right, top, row_h, k, &pal,
        );

        // Compact tags before value.
        let tag_face = font(9.8, true);
        let mut tag_span: Option<(u32, u32)> = None;
        for (word, mark) in tags.iter().rev() {
            let tw = c.text_size(word, tag_face).0 + px(10.0);
            let x1 = value_left - px(7.0);
            let x0 = x1 - tw;
            if x0 < label_x + px(96.0) {
                break;
            }
            let (ty0, ty1) = (px(top + row_h * 0.5 - 8.5), px(top + row_h * 0.5 + 8.5));
            let mc = mark_colour(*mark, &pal);
            c.round_rect((x0 as f32, ty0 as f32, x1 as f32, ty1 as f32), p(3.0), mc, mc, 0.85, Some(hair));
            c.text_mid(x0 + px(5.0), mid, word, tag_face, mc, false);
            tag_span = Some((x0.max(0) as u32, tag_span.map_or(x1.max(0) as u32, |(_, r)| r)));
            value_left = x0;
        }

        let mut text_x = label_x;
        if pending {
            c.draw_circle_aa(text_x as f32 + p(2.5), mid as f32, p(2.3).max(1.8), pal.warn, 1.0, None);
            text_x += px(9.0);
        }
        let lbl_face = font(if g.dock { 12.8 } else { 15.0 }, picked);
        let ink = if dim { pal.muted } else if picked { pal.text } else { pal.text_sec };
        let name = if pending { format!("{label} *") } else { label.clone() };
        let name = cut(&mut c, &name, lbl_face, (value_left - px(10.0) - text_x).max(20));
        c.text_mid(text_x, mid, &name, lbl_face, ink, false);
        hits.rows.push((i, rect(list_left, top, g.list_right, top + row_h), back, tag_span));
    }

    // Minimalist Carbon scroll bar when list overflows.
    if total > shown {
        let (st, sh) = (list_top_at, shown as f32 * row_h);
        let sb_x = g.list_right + 3.0;
        c.round_rect((p(sb_x), p(st), p(sb_x + 3.0), p(st + sh)), p(1.5), pal.border, pal.border, 0.8, None);
        let part = (sh * shown as f32 / total as f32).max(16.0);
        let at = st + (sh - part) * (top_row as f32 / (total - shown).max(1) as f32);
        c.round_rect((p(sb_x), p(at), p(sb_x + 3.0), p(at + part)), p(1.5), pal.accent, pal.accent, 0.95, None);
    }

    let body = font(14.0, false);
    if g.dock {
        // Inline active-row description strip (no bulky separate inspector box).
        let detail_top = list_top_at + shown as f32 * row_h + 6.0;
        let detail_bot = g.menus_top - 8.0;
        draw_dock_detail_strip(&mut c, v, list_left, content_right, detail_top, detail_bot, k, &pal);
        draw_hint_bar(&mut c, v, list_left, content_right, g.foot_line, g.h, k, &pal, &mut hits);
    } else {
        // Centered box fallback inspector column in Carbon style.
        let right = px(w - 28.0);
        let left = px(g.about_left);
        let mut floor = if v.bar.is_none() { px(g.foot_line - 10.0) } else { px(g.menus_top - 10.0) };
        let card_face = font(12.0, true);
        let line_face = font(12.5, false);

        if let Some(waiting) = &v.waiting {
            let height = px(44.0);
            let (y0, y1) = (floor - height, floor);
            c.round_rect((left as f32, y0 as f32, right as f32, y1 as f32), p(6.0), pal.surface, pal.surface, 0.95, None);
            c.round_rect((left as f32, y0 as f32, right as f32, y1 as f32), p(6.0), pal.warn, pal.warn, 0.75, Some(hair));
            let title = format!("{} ({})", waiting.title, waiting.rows.len());
            let tw = c.text_mid(left + px(12.0), y0 + px(14.0), &title, card_face, pal.warn, false);
            let how = cut(&mut c, &waiting.how, line_face, right - left - tw - px(32.0));
            c.text_mid(left + px(22.0) + tw, y0 + px(14.0), &how, line_face, pal.text_sec, false);
            let rows = cut(&mut c, &waiting.rows.join(", "), line_face, right - left - px(24.0));
            c.text_mid(left + px(12.0), y0 + px(31.0), &rows, line_face, pal.text, false);
            floor = y0 - px(8.0);
        }

        if let Some(live) = &v.live {
            let height = px(if live.memory.is_some() { 54.0 } else { 32.0 });
            let (y0, y1) = (floor - height, floor);
            if y0 > px(g.about_top + 140.0) {
                c.round_rect((left as f32, y0 as f32, right as f32, y1 as f32), p(6.0), pal.surface, pal.surface, 0.95, None);
                c.round_rect((left as f32, y0 as f32, right as f32, y1 as f32), p(6.0), pal.border, pal.border, 0.9, Some(hair));
                let tw = c.text_mid(left + px(12.0), y0 + px(16.0), &live.title, card_face, pal.muted, false);
                let big = Face::carbon_mono(((16.0 * k).round() as u32).max(9), true);
                let fw = c.text_mid(left + px(20.0) + tw, y0 + px(16.0), &live.figure, big, pal.ok, false);
                let rest = cut(&mut c, &live.line, line_face, right - left - tw - fw - px(40.0));
                c.text_mid(left + px(28.0) + tw + fw, y0 + px(16.0), &rest, line_face, pal.text_sec, false);
                if let Some(full) = live.memory {
                    let (bx0, bx1, by) = (left + px(12.0), right - px(12.0), y0 + px(30.0));
                    c.round_rect((bx0 as f32, by as f32, bx1 as f32, (by + px(5.0)) as f32), p(2.5), pal.well, pal.well, 1.0, None);
                    let fill = bx0 + ((bx1 - bx0) as f32 * full.clamp(0.0, 1.0)) as i32;
                    if fill > bx0 + px(4.0) {
                        let bar_col = if live.memory_full { pal.warn } else { pal.accent };
                        c.round_rect((bx0 as f32, by as f32, fill as f32, (by + px(5.0)) as f32), p(2.5), pal.accent_dim, bar_col, 1.0, None);
                    }
                    let mem = cut(&mut c, &live.memory_line, f_mono, right - left - px(24.0));
                    c.text_mid(left + px(12.0), y0 + px(44.0), &mem, f_mono, if live.memory_full { pal.warn } else { pal.muted }, false);
                }
                floor = y0 - px(8.0);
            }
        }

        if !v.graph.is_empty() && floor > px(g.about_top + 260.0) {
            let y = floor - px(84.0);
            for (j, (name, ink)) in [("Frame ms", pal.accent_hi), ("GPU %", pal.accent), ("VRAM %", pal.ok)].into_iter().enumerate() {
                let mid = y + px(12.0 + j as f32 * 24.0);
                c.text_mid(left, mid, name, f_mono, ink, false);
                let step = (right - left - px(78.0)) as f32 / 48.0;
                for (i, sample) in v.graph.iter().enumerate() {
                    let x = (left + px(78.0)) as f32 + i as f32 * step;
                    let gh = p(18.0) * (sample[j] / if j == 0 { 50.0 } else { 100.0 }).clamp(0.0, 1.0);
                    let base = (mid + px(9.0)) as f32;
                    c.shade((x, base - gh, x + step * 0.78, base), ink, ink, 0.9, 0.9);
                }
            }
            floor = y - px(6.0);
        }

        let head = font(20.0, true);
        let mut top = px(g.about_top);
        for line in wrapped(&mut c, &v.about_title, head, right - left) {
            let lh = c.text_size(&line, head).1;
            if top + lh > floor {
                break;
            }
            c.text_mid(left, top + lh / 2, &line, head, pal.text, false);
            top += lh;
        }
        top += px(8.0);
        c.shade((left as f32, top as f32, right as f32, top as f32 + hair), pal.accent, pal.border, 0.85, 0.8);
        top += px(12.0);
        let value_rows = if v.values.len() >= 2 { v.values.len().min(5) as i32 } else { 0 };
        let value_room = if value_rows > 0 { value_rows * (c.text_size("0", body).1 + px(2.0)) + px(8.0) } else { 0 };
        let text_floor = (floor - value_room).max(top);
        let mut parts: Vec<(&str, Rgb, i32)> = vec![(v.about.as_str(), pal.text_sec, px(8.0))];
        for note in &v.notes {
            let (lead, plain) = note.split_once('\t').unwrap_or((note, ""));
            if !lead.trim().is_empty() {
                parts.push((lead, pal.warn, px(2.0)));
            }
            if !plain.trim().is_empty() {
                parts.push((plain, pal.accent_hi, px(2.0)));
            }
        }
        for (text, colour, gap) in parts {
            for line in wrapped(&mut c, text, body, right - left) {
                let lh = c.text_size(&line, body).1;
                if top + lh > text_floor {
                    break;
                }
                c.text_mid(left, top + lh / 2, &line, body, colour, false);
                top += lh + px(2.0);
            }
            top += gap;
        }
        top += px(6.0);
        if v.values.len() >= 2 {
            let step = c.text_size("0", body).1 + px(3.0);
            let fit = (((floor - top) / step.max(1)).max(0) as usize).min(v.values.len());
            let marked = v.choosing.unwrap_or_else(|| v.values.iter().position(|(_, now)| *now).unwrap_or(0));
            if fit > 0 {
                let first = marked.saturating_sub(fit / 2).min(v.values.len() - fit);
                for (n, (value, current)) in v.values[first..first + fit].iter().enumerate() {
                    let index = first + n;
                    let chosen = v.choosing == Some(index);
                    let face = if *current || chosen { font(14.0, true) } else { body };
                    let lh = c.text_size(value, face).1;
                    let line = top + n as i32 * step;
                    if chosen {
                        c.round_rect((left as f32, line as f32, right as f32, (line + lh) as f32), p(4.0), pal.elevated, pal.elevated, 0.96, None);
                    }
                    if *current {
                        c.shade((left as f32, line as f32, (left + px(3.0)) as f32, (line + lh) as f32), pal.accent, pal.accent, 1.0, 1.0);
                    }
                    let shown = cut(&mut c, value, face, right - left - px(14.0));
                    c.text_mid(left + px(12.0), line + lh / 2, &shown, face, if *current || chosen { pal.text } else { pal.text_sec }, false);
                }
            }
        }
        draw_hint_bar(&mut c, v, LIST_LEFT, w - LIST_LEFT, g.foot_line, h, k, &pal, &mut hits);
    }

    // Action bar (compact Carbon pills + popup menus).
    if v.compact && let Some(bar) = &v.bar {
        let profile = bar.menus.iter().position(|m| m.prefix.is_some());
        let profile_label = profile.map(|i| {
            let m = &bar.menus[i];
            format!("{} {}", m.prefix.clone().unwrap_or_default(), m.label)
        });
        let mut buttons: Vec<(Hit, f32, f32, String, f32)> = Vec::with_capacity(7);
        let (t1, t2) = (g.menus_top, g.bar_top);
        let cw = content_right - list_left;
        if g.dock {
            let gap = 5.0;
            let row1_slots = [
                profile.map(|i| (Hit::Bar(BarSpot::Menu(i)), profile_label.clone().unwrap_or_default())),
                bar.save_data.filter(|&i| i < bar.menus.len()).map(|i| (Hit::Bar(BarSpot::Menu(i)), bar.menus[i].label.clone())),
                Some((Hit::More, "More actions".to_owned())),
            ];
            let active_r1: Vec<(Hit, String)> = row1_slots.into_iter().flatten().collect();
            let r1_w = (cw - gap * active_r1.len().saturating_sub(1) as f32) / active_r1.len().max(1) as f32;
            for (idx, (hit, lbl)) in active_r1.into_iter().enumerate() {
                let x0 = list_left + idx as f32 * (r1_w + gap);
                buttons.push((hit, x0, x0 + r1_w, lbl, t1));
            }
            let close_w = 72.0;
            let zip_w = 76.0;
            let more_w = 34.0;
            let save_x0 = list_left + close_w + gap + zip_w + gap;
            let save_x1 = content_right - more_w - SPLIT_GAP;
            buttons.push((Hit::Bar(BarSpot::Close), list_left, list_left + close_w, "Close".to_owned(), t2));
            buttons.push((Hit::Bar(BarSpot::Zip), list_left + close_w + gap, list_left + close_w + gap + zip_w, "Zip logs".to_owned(), t2));
            buttons.push((Hit::Bar(BarSpot::Save), save_x0, save_x1, "Save changes".to_owned(), t2));
            buttons.push((Hit::Bar(BarSpot::SaveMore), save_x1 + SPLIT_GAP, content_right, String::new(), t2));
        } else {
            if let (Some(i), Some(label)) = (profile, profile_label) {
                buttons.push((Hit::Bar(BarSpot::Menu(i)), 28.0, 240.0, label, t1));
            }
            if let Some(i) = bar.save_data.filter(|&i| i < bar.menus.len()) {
                buttons.push((Hit::Bar(BarSpot::Menu(i)), 248.0, 398.0, bar.menus[i].label.clone(), t1));
            }
            buttons.push((Hit::Bar(BarSpot::Zip), 406.0, 512.0, "Zip logs".to_owned(), t1));
            buttons.push((Hit::More, 520.0, 680.0, "More actions".to_owned(), t1));
            buttons.push((Hit::Bar(BarSpot::Close), 700.0, 830.0, "Close".to_owned(), t2));
            buttons.push((Hit::Bar(BarSpot::Save), 840.0, 1098.0, "Save changes".to_owned(), t2));
            buttons.push((Hit::Bar(BarSpot::SaveMore), 1102.0, 1152.0, String::new(), t2));
        }
        let open_from = bar.open.as_ref().map(|m| m.from);
        for (target, x0, x1, label, top) in &buttons {
            let (x0, x1, top) = (*x0, *x1, *top);
            let opened = matches!(target, Hit::Bar(spot) if open_from == Some(*spot));
            let focused = v.shortcut == Some(*target) || opened;
            let save_part = matches!(target, Hit::Bar(BarSpot::Save | BarSpot::SaveMore));
            let primary = focused || (v.shortcut.is_none() && open_from.is_none() && save_part);
            let fill = if focused { pal.text } else if primary { pal.accent } else { pal.surface };
            let text_ink = if focused { pal.ink } else if primary { pal.cta_ink } else { pal.text };
            c.round_rect((p(x0), p(top), p(x1), p(top + BAR_H)), p(6.0), fill, fill, if primary { 1.0 } else { 0.92 }, None);
            if !primary {
                c.round_rect((p(x0), p(top), p(x1), p(top + BAR_H)), p(6.0), pal.border_strong, pal.border_strong, 0.85, Some(hair));
            }
            if label.is_empty() {
                c.rail_icon(p((x0 + x1) * 0.5), p(top + BAR_H * 0.5), p(11.0), IconKind::ChevronDown, text_ink, 1.0);
            } else {
                let face = font(if g.dock { 11.5 } else { 13.5 }, true);
                let label = cut(&mut c, label, face, px(x1 - x0 - 12.0));
                let tx = px((x0 + x1) * 0.5) - c.text_size(&label, face).0 / 2;
                c.text_mid(tx, px(top + BAR_H * 0.5), &label, face, text_ink, false);
            }
            hits.shortcuts.push((*target, rect(x0, top, x1, top + BAR_H)));
        }
        if let Some(menu) = &bar.open {
            let mut places = place_bar(&mut c, bar, v.text, k, &g);
            places.spots = buttons
                .iter()
                .filter_map(|(target, x0, x1, _, top)| match target {
                    Hit::Bar(spot) => Some((*spot, *x0, *x1, *top)),
                    _ => None,
                })
                .collect();
            if let Some(save) = places.spots.iter().find(|s| s.0 == BarSpot::Save).map(|s| s.1) {
                if let Some(more) = places.spots.iter_mut().find(|s| s.0 == BarSpot::SaveMore) {
                    more.1 = save;
                }
            }
            draw_menu(&mut c, menu, &places, v.text, k, &pal, &mut hits);
        }
    } else if let Some(bar) = &v.bar {
        let places = place_bar(&mut c, bar, v.text, k, &g);
        draw_bar(&mut c, bar, &places, k, &pal, &mut hits);
        if let Some(menu) = &bar.open {
            draw_menu(&mut c, menu, &places, v.text, k, &pal, &mut hits);
        }
    }

    // Reset confirmation modal in Carbon style.
    if let Some(q) = &v.question {
        let half = (w / 2.0 - 16.0).min(260.0);
        let (x0, y0, x1, y1) = (w / 2.0 - half, h / 2.0 - 104.0, w / 2.0 + half, h / 2.0 + 104.0);
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(10.0), pal.surface, pal.surface, 1.0, None);
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(10.0), pal.border_strong, pal.border_strong, 1.0, Some(p(1.5)));
        c.round_rect((p(x0 + 16.0), p(y0), p(x1 - 16.0), p(y0 + 2.5)), p(1.2), pal.accent, pal.accent, 1.0, None);
        c.text_mid(px(x0 + 24.0), px(y0 + 36.0), &q.title, font(18.0, true), pal.text, false);
        let mut at = px(y0 + 62.0);
        for line in wrapped(&mut c, &q.text, body, px(x1 - x0 - 48.0)) {
            let lh = c.text_size(&line, body).1;
            c.text_mid(px(x0 + 24.0), at + lh / 2, &line, body, pal.text_sec, false);
            at += lh + px(2.0);
        }
        let face = font(13.0, true);
        let mut x = x1 - 24.0;
        for (word, filled) in [(&q.no, false), (&q.yes, true)] {
            let bw = c.text_size(word, face).0 as f32 / k + 28.0;
            let (bx0, by0, by1) = (x - bw, y1 - 56.0, y1 - 22.0);
            let mid = px((by0 + by1) * 0.5);
            hits.answers.push((filled, rect(bx0, by0, x, by1)));
            if filled {
                c.round_rect((p(bx0), p(by0), p(x), p(by1)), p(7.0), pal.accent, pal.accent, 1.0, None);
                c.text_mid(px(bx0 + 14.0), mid, word, face, pal.cta_ink, false);
            } else {
                c.round_rect((p(bx0), p(by0), p(x), p(by1)), p(7.0), pal.well, pal.well, 0.95, None);
                c.round_rect((p(bx0), p(by0), p(x), p(by1)), p(7.0), pal.border_strong, pal.border_strong, 0.95, Some(hair));
                c.text_mid(px(bx0 + 14.0), mid, word, face, pal.text, false);
            }
            x = bx0 - 10.0;
        }
    }

    // Text box modal in Carbon style.
    if let Some(tb) = &v.text_box {
        hits.typing = true;
        let half = (w / 2.0 - 16.0).min(310.0);
        let (x0, y0, x1, y1) = (w / 2.0 - half, h / 2.0 - 196.0, w / 2.0 + half, h / 2.0 + 196.0);
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(10.0), pal.surface, pal.surface, 1.0, None);
        c.round_rect((p(x0), p(y0), p(x1), p(y1)), p(10.0), pal.border_strong, pal.border_strong, 1.0, Some(p(1.5)));
        c.text_mid(px(x0 + 20.0), px(y0 + 30.0), &tb.title, font(18.0, true), pal.text, false);
        let (fx0, fy0, fx1, fy1) = (x0 + 20.0, y0 + 52.0, x1 - 20.0, y0 + 90.0);
        c.round_rect((p(fx0), p(fy0), p(fx1), p(fy1)), p(6.0), pal.well, pal.well, 1.0, None);
        c.round_rect((p(fx0), p(fy0), p(fx1), p(fy1)), p(6.0), pal.accent, pal.accent, 0.95, Some(hair));
        let face = font(15.0, false);
        let mut shown = format!("{}|", tb.text);
        let room = px(fx1 - fx0 - 20.0);
        while shown.chars().count() > 1 && c.text_size(&shown, face).0 > room {
            shown.remove(0);
        }
        c.text_mid(px(fx0 + 10.0), px((fy0 + fy1) * 0.5), &shown, face, pal.text, false);
        let (kx0, ky0) = (x0 + 20.0, fy1 + 14.0);
        let kw = (x1 - x0 - 40.0) / 10.0;
        let kh = 36.0;
        let key_face = Face::carbon_mono(((13.0 * k).round() as u32).max(8), true);
        for (i, label) in tb.keys.iter().enumerate() {
            let (row, col, span) = if i < 50 { (i / 10, i % 10, 1.0) } else { (5, (i - 50) * 2, 2.0) };
            let bx0 = kx0 + col as f32 * kw + 2.0;
            let by0 = ky0 + row as f32 * (kh + 4.0);
            let (bx1, by1) = (bx0 + kw * span - 4.0, by0 + kh);
            hits.keys.push((i, rect(bx0, by0, bx1, by1)));
            let on = i == tb.at;
            if on {
                c.round_rect((p(bx0), p(by0), p(bx1), p(by1)), p(5.0), pal.accent, pal.accent, 1.0, None);
            } else {
                c.round_rect((p(bx0), p(by0), p(bx1), p(by1)), p(5.0), pal.elevated, pal.elevated, 1.0, None);
            }
            let tw = c.text_size(label, key_face).0 as f32 / k;
            c.text_mid(px((bx0 + bx1) * 0.5 - tw * 0.5), px((by0 + by1) * 0.5), label, key_face, if on { pal.cta_ink } else { pal.text }, false);
        }
        let hy = ky0 + 6.0 * (kh + 4.0) + 12.0;
        for (n, line) in wrapped(&mut c, &tb.hint, body, px(x1 - x0 - 40.0)).into_iter().enumerate() {
            c.text_mid(px(x0 + 20.0), px(hy) + n as i32 * px(16.0), &line, body, pal.text_sec, false);
        }
    }
    Some((c, hits))
}

/// The menu painted for an output `width` x `height` as the overlay takes a painted picture:
/// its size and RGBA pixels, translucent Carbon glass backdrop (`~80%` alpha so GPU Dual-Kawase
/// blur shines through); none if it does not fit. Where its parts are is kept for clicks ([`hit_at`]).
pub fn paint(v: &MenuView, width: u32, height: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let side = if !v.dock { 0 } else if v.dock_right { 2 } else { 1 };
    super::MENU_DOCK.store(side, std::sync::atomic::Ordering::Relaxed);
    let (picture, hits) = paint_scaled(v, (width, height), height.saturating_mul(v.scale) / 100)?;
    keep_places(hits);
    Some(picture)
}

/// Whether the menu can be painted for an output `width` x `height` without disturbing `LAST`.
pub fn fits(v: &MenuView, width: u32, height: u32) -> bool {
    paint_scaled(v, (width, height), height.saturating_mul(v.scale) / 100).is_some()
}

/// [`paint`], laid out at `scale` lines high, with where its parts sit.
fn paint_scaled(
    v: &MenuView,
    (width, height): (u32, u32),
    scale: u32,
) -> Option<((u32, u32, Vec<[u8; 4]>), Hits)> {
    let (c, mut hits) = render_in(v, scale, height)?;
    if c.width > width.max(1) || c.height > height.max(1) {
        let fits = (scale as f32 * width as f32 / c.width as f32)
            .min(scale as f32 * height as f32 / c.height as f32) as u32;
        if fits < 200 || fits >= scale {
            return None;
        }
        return paint_scaled(v, (width, height), fits);
    }
    let pal = carbon();
    // `v.see` is see-through percentage (default 20% -> alpha 204 / ~80% opaque) so GPU Dual-Kawase blur shines through.
    let ground_alpha = ((100 - u32::from(v.see.min(100))) * 255 / 100) as u8;
    let mut px = c.rgba_glass(pal.bg_top, pal.bg_bot, pal.rail_bg, ground_alpha);

    if let Some([x, y, right, bottom]) = hits.window {
        for row in y..bottom.min(c.height) {
            let offset = (row * c.width) as usize;
            for pixel in &mut px[offset + x as usize..offset + right.min(c.width) as usize] {
                pixel[3] = 0;
            }
        }
    }

    // Round outer corners for floating Peek pill and centered box; docked drawer stays flush edge-to-edge.
    if v.preview || !v.dock {
        let r = if v.preview { c.height / 2 } else { (c.width / 100).min(c.height / 2) };
        for y in 0..r {
            for x in 0..r {
                if (r - x).pow(2) + (r - y).pow(2) > r * r {
                    for row in [y, c.height - 1 - y] {
                        for col in [x, c.width - 1 - x] {
                            px[(row * c.width + col) as usize][3] = 0;
                        }
                    }
                }
            }
        }
    }

    hits.output = (width, height);
    hits.at = super::middle_at((c.width, c.height), (width, height));
    Some(((c.width, c.height, px), hits))
}
