mod controls;
mod panel;
mod timeline;
use crate::{
    entities::{render::Studio, *},
    features::{
        capture::{self, Mode},
        export::{self, Format, Options, Report},
        privacy,
    },
    shared::{files, tr, ui::*},
};
use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        UI::WindowsAndMessaging::*,
    },
    core::{HSTRING, w},
};

use crate::entities::Style;
type Cx<'a> = Context<'a, Editor>;
type Hit = Rc<Cell<Bounds<Pixels>>>;
type Pos = Point<Pixels>;
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Style,
    Privacy,
    Export,
}
#[derive(Clone, Copy, PartialEq)]
enum Pop {
    Source,
    Help,
}
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Pad,
    Radius,
    Shadow,
    Zoom,
    Cursor,
    Start,
    End,
    Seek,
    Box,
}
#[derive(Clone, Copy, PartialEq)]
enum Job {
    None,
    Capture,
    Scan,
    Save,
}
enum Notice {
    Time(u32, bool),
    Recorded(Result<Option<Clip>, String>),
    Progress(u32, u32),
    Masks(Result<Vec<Cover>, String>),
    File(Result<(Report, PathBuf, bool), String>),
}
#[derive(Clone)]
struct Motion {
    drag: Drag,
    track: Hit,
    from: Pos,
    now: Pos,
}
pub struct Editor {
    focus: FocusHandle,
    mode: Mode,
    tab: Tab,
    pop: Option<Pop>,
    wide: bool,
    logo: Art,
    swatches: Vec<Art>,
    clip: Arc<Clip>,
    edit: Edit,
    past: Vec<Edit>,
    future: Vec<Edit>,
    dirty: bool,
    ms: u32,
    player: Option<(Instant, u32)>,
    movement: Option<Motion>,
    draw: bool,
    preview: Option<Art>,
    studio: Option<(Style, u32, u32, Studio)>,
    redraw: bool,
    strip: Vec<Art>,
    strip_dirty: bool,
    opt: Options,
    job: Job,
    tx: Sender<Notice>,
    rx: Receiver<Notice>,
    flag: Arc<AtomicU8>,
    progress: u32,
    pass: u32,
    rolling: bool,
    paused: bool,
    mask_page: usize,
    last: Option<PathBuf>,
    info: String,
    error: bool,
    alert: Option<(String, Instant)>,
    auto: bool,
    owner: HWND,
}
fn native(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).unwrap().as_raw() {
        RawWindowHandle::Win32(handle) => HWND(handle.hwnd.get() as _),
        _ => unreachable!(),
    }
}
fn confirm(owner: HWND, message: &str) -> bool {
    unsafe {
        MessageBoxW(
            Some(owner),
            &HSTRING::from(message),
            w!("RustTake"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}
fn stamp(value: u32) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        value / 60000,
        value / 1000 % 60,
        value % 1000 / 10
    )
}
fn track(hit: &Hit) -> impl IntoElement {
    let hit = hit.clone();
    canvas(move |bounds, _, _| hit.set(bounds), |_, _, _, _| {})
        .absolute()
        .inset_0()
}
fn fraction(b: Bounds<Pixels>, x: Pixels) -> f32 {
    (f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.)).clamp(0., 1.)
}
impl Editor {
    pub fn new(clip: Clip, window: &mut Window, cx: &mut Cx) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let (tx, rx) = mpsc::channel();
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.upgrade().is_none_or(|e| e.read(cx).can_close())
        });
        cx.spawn_in(window, async move |this, cx| {
            let mut delay = 50;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let Ok(next) = this.update_in(cx, |v, win, cx| v.tick(win, cx)) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        let edit = Edit::new(clip.duration);
        Self {
            focus,
            mode: Mode::Screen,
            tab: Tab::Style,
            pop: None,
            wide: false,
            logo: logo(),
            swatches: (0..render::COLORS.len())
                .map(|i| art(render::backdrop(i, 140, 84)))
                .collect(),
            clip: Arc::new(clip),
            edit,
            past: vec![],
            future: vec![],
            dirty: false,
            ms: 0,
            player: None,
            movement: None,
            draw: false,
            preview: None,
            studio: None,
            redraw: true,
            strip: vec![],
            strip_dirty: true,
            opt: Options::default(),
            job: Job::None,
            tx,
            rx,
            flag: Arc::new(AtomicU8::new(0)),
            progress: 0,
            pass: 0,
            rolling: false,
            paused: false,
            mask_page: 0,
            last: None,
            info: String::new(),
            error: false,
            alert: None,
            auto: true,
            owner: native(window),
        }
    }
    fn can_close(&self) -> bool {
        if self.job == Job::Save {
            return false;
        }
        if self.job == Job::Capture
            && !confirm(
                self.owner,
                tr(
                    "Discard the current recording and close RustTake?",
                    "Отменить текущую запись и закрыть RustTake?",
                ),
            )
        {
            return false;
        }
        if self.dirty
            && !self.clip.demo
            && !confirm(
                self.owner,
                tr(
                    "Close without saving your edits?",
                    "Закрыть без сохранения текущего монтажа?",
                ),
            )
        {
            return false;
        }
        self.flag.store(capture::DISCARD, Ordering::Relaxed);
        true
    }
    fn begin(&mut self, job: Job) {
        self.job = job;
        self.pop = None;
        self.player = None;
        self.draw = false;
        self.movement = None;
        self.flag = Arc::new(AtomicU8::new(0));
        self.progress = 0;
        self.pass = 1;
        self.info.clear();
        self.error = false;
        self.alert = None;
    }
    fn tell(&mut self, msg: impl Into<String>) {
        self.alert = Some((msg.into(), Instant::now()));
    }
    fn fail(&mut self, why: String) {
        self.info = why.clone();
        self.error = true;
        self.tell(why);
    }
    fn change(&mut self) {
        if self.past.len() >= 60 {
            self.past.remove(0);
        }
        self.past.push(self.edit.clone());
        self.future.clear();
        self.dirty = true;
        self.redraw = true;
        self.info.clear();
        self.last = None;
    }
    fn undo(&mut self, forward: bool) {
        if self.job != Job::None {
            return;
        }
        let (from, to) = if forward {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(value) = from.pop() {
            to.push(std::mem::replace(&mut self.edit, value));
            self.strip_dirty = true;
            self.redraw = true;
            self.dirty = true;
            self.player = None;
            self.ms = self.ms.clamp(self.edit.start, self.edit.end - 1);
            self.mask_page = 0;
            self.last = None;
            self.info.clear();
        }
    }
    fn record(&mut self, rolling: bool, window: &mut Window) {
        if self.job != Job::None {
            return;
        }
        if self.dirty
            && !self.clip.demo
            && !confirm(
                self.owner,
                tr(
                    "A new recording will replace your current clip. Continue?",
                    "После новой записи текущий клип исчезнет из редактора. Продолжить?",
                ),
            )
        {
            return;
        }
        self.begin(Job::Capture);
        self.rolling = rolling;
        self.paused = false;
        let (tx, mode, flag) = (self.tx.clone(), self.mode, self.flag.clone());
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.owner, &mut r);
        }
        let center = POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        };
        window.minimize_window();
        std::thread::spawn(move || {
            let reply = capture::record(mode, center, rolling, flag, |ms, paused| {
                tx.send(Notice::Time(ms, paused)).is_ok()
            })
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Notice::Recorded(reply));
        });
    }
    fn scan(&mut self, thorough: bool) {
        if self.job != Job::None {
            return;
        }
        self.begin(Job::Scan);
        let (tx, clip, flag) = (self.tx.clone(), self.clip.clone(), self.flag.clone());
        std::thread::spawn(move || {
            let mut last = 101;
            let reply = privacy::scan(&clip, thorough, |percent| {
                anyhow::ensure!(
                    flag.load(Ordering::Relaxed) == 0,
                    tr("Scan cancelled", "Проверка отменена")
                );
                if last != percent {
                    let _ = tx.send(Notice::Progress(1, percent));
                    last = percent;
                }
                Ok(())
            })
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Notice::Masks(reply));
        });
    }
    fn save(&mut self, copy: bool) {
        if self.job != Job::None {
            return;
        }
        self.player = None;
        self.tab = Tab::Export;
        self.wide = false;
        self.pop = None;
        if copy
            && let Some(path) = &self.last
            && path.is_file()
        {
            match files::copy_file(self.owner, path) {
                Ok(()) => self.tell(tr("File copied", "Файл скопирован")),
                Err(e) => self.fail(e.to_string()),
            }
            return;
        }
        let ext = self.opt.format.extension();
        let result = if copy {
            files::automatic(ext).map(Some)
        } else {
            files::dialog(self.owner, ext)
        };
        let path = match result {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(e) => {
                self.fail(e.to_string());
                return;
            }
        };
        self.begin(Job::Save);
        let (tx, clip, edit, opt, flag) = (
            self.tx.clone(),
            self.clip.clone(),
            self.edit.clone(),
            self.opt,
            self.flag.clone(),
        );
        std::thread::spawn(move || {
            let mut last = (0, 0);
            let result = export::save(&path, &clip, &edit, opt, |pass, pct| {
                anyhow::ensure!(
                    flag.load(Ordering::Relaxed) == 0,
                    tr("Export cancelled", "Экспорт отменён")
                );
                if (pass, pct) != last {
                    last = (pass, pct);
                    let _ = tx.send(Notice::Progress(pass, pct));
                }
                Ok(())
            })
            .map(|info| (info, path, copy))
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Notice::File(result));
        });
    }
    fn tick(&mut self, window: &mut Window, cx: &mut Cx) -> u64 {
        let mut refresh = false;
        while let Ok(event) = self.rx.try_recv() {
            refresh = true;
            match event {
                Notice::Time(ms, paused) => {
                    self.progress = ms;
                    self.paused = paused;
                }
                Notice::Recorded(result) => {
                    self.job = Job::None;
                    unsafe {
                        if IsIconic(self.owner).as_bool() {
                            let _ = ShowWindow(self.owner, SW_RESTORE);
                        }
                    }
                    window.activate_window();
                    window.focus(&self.focus, cx);
                    match result {
                        Err(e) => self.fail(e),
                        Ok(None) => self.tell(tr("Recording cancelled", "Запись отменена")),
                        Ok(Some(clip)) => {
                            let mut edit = Edit::new(clip.duration);
                            edit.style = self.edit.style.clone();
                            self.clip = Arc::new(clip);
                            self.edit = edit;
                            self.ms = 0;
                            self.dirty = true;
                            self.mask_page = 0;
                            self.past.clear();
                            self.future.clear();
                            self.last = None;
                            self.redraw = true;
                            self.strip_dirty = true;
                            self.studio = None;
                            self.tab = Tab::Style;
                            self.wide = false;
                            if self.auto {
                                self.scan(false);
                            }
                        }
                    }
                }
                Notice::Progress(pass, pct) => {
                    self.pass = pass;
                    self.progress = pct;
                }
                Notice::Masks(result) => {
                    self.job = Job::None;
                    match result {
                        Ok(list) => {
                            let n = list.len();
                            let replaced = self
                                .edit
                                .covers
                                .iter()
                                .any(|m| m.label != tr("Manual", "Вручную"));
                            self.edit
                                .covers
                                .retain(|m| m.label == tr("Manual", "Вручную"));
                            self.edit.covers.extend(list);
                            self.mask_page = 0;
                            self.past.clear();
                            self.future.clear();
                            self.last = None;
                            self.redraw = true;
                            self.strip_dirty = true;
                            if replaced || n > 0 {
                                self.tab = Tab::Privacy;
                                self.dirty = true;
                            }
                            self.tell(if n > 0 {
                                format!(
                                    "{}  {n}. {}",
                                    tr("Masks found", "Найдено масок"),
                                    tr("Review before sharing", "Проверьте результат")
                                )
                            } else {
                                tr(
                                    "No matches found. Review the clip before sharing.",
                                    "Совпадений нет. Проверьте запись перед отправкой",
                                )
                                .to_string()
                            });
                        }
                        Err(e) => {
                            self.tab = Tab::Privacy;
                            self.fail(e)
                        }
                    }
                }
                Notice::File(result) => {
                    self.job = Job::None;
                    match result {
                        Ok((report, path, copy)) => {
                            self.dirty = false;
                            self.info = format!(
                                "{} × {}   {} FPS   {:.2} {}",
                                report.width,
                                report.height,
                                report.fps,
                                report.bytes as f32 / 1e6,
                                tr("MB", "МБ")
                            );
                            self.last = Some(path.clone());
                            if copy {
                                match files::copy_file(self.owner, &path) {
                                    Ok(()) => self.tell(tr(
                                        "Saved in Videos and copied",
                                        "Сохранено в «Видео» и скопировано",
                                    )),
                                    Err(_) => self.tell(tr(
                                        "File saved. Clipboard is busy.",
                                        "Файл сохранён. Буфер обмена занят",
                                    )),
                                }
                            } else {
                                self.tell(tr("File saved", "Файл сохранён"));
                            }
                        }
                        Err(e) => self.fail(e),
                    }
                }
            }
        }
        if self.alert.as_ref().is_some_and(|(_, time)| {
            time.elapsed() > Duration::from_secs(if self.error { 10 } else { 4 })
        }) {
            self.alert = None;
            refresh = true;
        }
        if let Some((at, beg)) = self.player {
            let ms = beg + (at.elapsed().as_secs_f32() * 1000. * self.edit.speed) as u32;
            self.ms = ms.min(self.edit.end - 1);
            if ms >= self.edit.end {
                self.player = None;
            }
            self.redraw = true;
            refresh = true;
        }
        if refresh {
            cx.notify();
        }
        if self.player.is_some() {
            20
        } else if self.job != Job::None {
            55
        } else {
            100
        }
    }
    fn play(&mut self) {
        if self.player.take().is_none() {
            if self.ms >= self.edit.end - 1 || self.ms < self.edit.start {
                self.ms = self.edit.start
            }
            self.player = Some((Instant::now(), self.ms));
            self.draw = false;
        }
    }
    fn step(&mut self, forward: bool) {
        self.player = None;
        let i = self.clip.index(self.ms);
        let idx = if forward {
            (i + 1).min(self.clip.frames.len() - 1)
        } else if self.ms > self.clip.frames[i].ms {
            i
        } else {
            i.saturating_sub(1)
        };
        self.ms = self.clip.frames[idx]
            .ms
            .clamp(self.edit.start, self.edit.end - 1);
        self.redraw = true;
    }
    fn update_art(&mut self, w: u32, h: u32, window: &mut Window) {
        if self.job == Job::Scan {
            return;
        }
        if !self
            .studio
            .as_ref()
            .is_some_and(|(s, a, b, _)| s == &self.edit.style && *a == w && *b == h)
        {
            self.studio = Some((
                self.edit.style.clone(),
                w,
                h,
                Studio::new(w, h, &self.edit.style),
            ));
            self.redraw = true;
        }
        if self.redraw {
            let fresh = self
                .studio
                .as_mut()
                .unwrap()
                .3
                .render(&self.clip, &self.edit, self.ms);
            match fresh {
                Ok(map) => {
                    if let Some(old) = self.preview.replace(art(map)) {
                        let _ = window.drop_image(old);
                    }
                }
                Err(e) => self.fail(e.to_string()),
            }
            self.redraw = false;
        }
        if self.strip_dirty {
            for tile in self.strip.drain(..) {
                let _ = window.drop_image(tile);
            }
            let mut simple = self.edit.clone();
            simple.style.pad = 0;
            simple.style.radius = 0;
            simple.style.shadow = 0;
            let (tw, th) = fit(self.clip.w, self.clip.h, 192);
            let mut render = Studio::new(tw, th, &simple.style);
            for k in 0..14 {
                if let Ok(map) =
                    render.render(&self.clip, &simple, self.clip.duration * (k * 2 + 1) / 28)
                {
                    self.strip.push(art(map))
                }
            }
            self.strip_dirty = false;
        }
    }
    fn switch(&mut self, t: Tab) {
        self.tab = t;
        self.pop = None;
        self.draw = false;
        self.wide = false;
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.flag.store(capture::DISCARD, Ordering::Relaxed);
    }
}
