use super::*;
impl Editor {
    fn top(&self, cx: &mut Cx, compact: bool) -> Div {
        let (key, caption) = match self.mode {
            Mode::Screen => ("display", tr("Screen", "Экран")),
            Mode::Window => ("window", tr("Window", "Окно")),
            Mode::Region => ("region", tr("Region", "Область")),
        };
        let recording = self.job == Job::Capture;
        let mut chrome = row().h_full().ml(px(10.));
        for (i, key, area) in [
            (0, "min", WindowControlArea::Min),
            (1, "max", WindowControlArea::Max),
            (2, "close", WindowControlArea::Close),
        ] {
            chrome = chrome.child(
                row()
                    .id(("chrome", i as usize))
                    .h_full()
                    .w(px(40.))
                    .justify_center()
                    .window_control_area(area)
                    .hover(move |s| s.bg(rgb(if i == 2 { 0xd33130 } else { 0x2d2e32 })))
                    .child(icon(key, 15., SOFT))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        match i {
                            0 => window.minimize_window(),
                            1 => window.zoom_window(),
                            _ => {
                                if v.can_close() {
                                    window.remove_window()
                                }
                            }
                        }
                        cx.notify();
                    })),
            );
        }
        let title = row()
            .h_full()
            .gap(px(8.))
            .pl(px(18.))
            .pr(px(19.))
            .window_control_area(WindowControlArea::Drag)
            .child(img(self.logo.clone()).size(px(28.)))
            .when(!compact, |s| {
                s.child(label("RustTake", 17., WHITE).font_weight(FontWeight::BOLD))
            });
        let bar = row()
            .h(px(58.))
            .w_full()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex_none()
            .child(title)
            .child(sep())
            .child(div().w(px(16.)));
        let bar = if recording {
            bar.child(
                btn("finish")
                    .bg(rgb(0x482b24))
                    .child(icon("stop", 16., ACCENT))
                    .child(format!(
                        "{}   {}",
                        tr("Done", "Готово"),
                        stamp(self.progress)
                    ))
                    .on_click(
                        cx.listener(|v, _, _, _| v.flag.store(capture::STOP, Ordering::Relaxed)),
                    ),
            )
            .child(
                btn("pause-rec")
                    .child(if self.paused {
                        tr("Resume", "Продолжить")
                    } else {
                        tr("Pause", "Пауза")
                    })
                    .on_click(
                        cx.listener(|v, _, _, _| v.flag.store(capture::PAUSE, Ordering::Relaxed)),
                    ),
            )
            .child(btn("discard-rec").child(tr("Cancel", "Отмена")).on_click(
                cx.listener(|v, _, _, _| v.flag.store(capture::DISCARD, Ordering::Relaxed)),
            ))
        } else {
            bar.child(
                row()
                    .gap(px(1.))
                    .bg(rgb(0x444349))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .child(
                        btn("start")
                            .rounded_none()
                            .bg(rgb(RAISED))
                            .child(icon("rec", 17., ACCENT))
                            .child(tr("Record", "Записать"))
                            .on_click(cx.listener(|v, _, w, cx| {
                                v.record(false, w);
                                cx.notify()
                            })),
                    )
                    .child(
                        btn("source")
                            .rounded_none()
                            .bg(rgb(RAISED))
                            .child(icon(key, 16., SOFT))
                            .child(caption)
                            .child(icon("arrow", 12., MUTED))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.pop = if v.pop == Some(Pop::Source) {
                                    None
                                } else {
                                    Some(Pop::Source)
                                };
                                cx.notify()
                            })),
                    ),
            )
            .child(
                btn("replay")
                    .ml(px(6.))
                    .text_color(rgb(SOFT))
                    .child(icon("history", 16., SOFT))
                    .child(tr("Replay 30s", "Повтор 30 с"))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.record(true, w);
                        cx.notify()
                    })),
            )
        };
        bar.child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            btn("help")
                .w(px(30.))
                .px_0()
                .child(icon("help", 17., MUTED))
                .on_click(cx.listener(|v, _, _, cx| {
                    v.pop = Some(Pop::Help);
                    v.player = None;
                    cx.notify()
                })),
        )
        .child(
            btn("copy")
                .mx(px(6.))
                .child(icon("copy", 16., SOFT))
                .when(!compact, |s| s.child(tr("Copy", "Копировать")))
                .on_click(cx.listener(|v, _, _, cx| {
                    v.save(true);
                    cx.notify()
                })),
        )
        .child(
            hot("export")
                .px(px(15.))
                .child(icon("export", 16., 0x231914))
                .child(tr("Export", "Экспорт"))
                .on_click(cx.listener(|v, _, _, cx| {
                    if v.job != Job::Capture {
                        v.switch(Tab::Export)
                    }
                    cx.notify()
                })),
        )
        .child(chrome)
    }
    fn popup(&self, which: Pop, compact: bool, cx: &mut Cx) -> Div {
        let mut cover = div().absolute().inset_0().occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(|v, _, _, cx| {
                v.pop = None;
                cx.notify()
            }),
        );
        let body = col()
            .occlude()
            .bg(rgb(0x232429))
            .border_1()
            .border_color(rgb(0x414249))
            .rounded(px(13.))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if which == Pop::Source {
            let mut list = body
                .absolute()
                .left(px(if compact { 90. } else { 163. }))
                .top(px(50.))
                .p(px(6.))
                .w(px(304.));
            for (i, mode, ico, heading, detail) in [
                (
                    0,
                    Mode::Screen,
                    "display",
                    tr("Full screen", "Весь экран"),
                    tr(
                        "The display containing RustTake",
                        "Монитор, на котором открыт RustTake",
                    ),
                ),
                (
                    1,
                    Mode::Region,
                    "region",
                    tr("Region", "Область"),
                    tr(
                        "Drag to select part of a display",
                        "Выделите прямоугольник мышью",
                    ),
                ),
                (
                    2,
                    Mode::Window,
                    "window",
                    tr("Single window", "Одно окно"),
                    tr(
                        "Click the app you want to record",
                        "Выберите приложение щелчком",
                    ),
                ),
            ] {
                list = list.child(
                    btn(("source-item", i as usize))
                        .h(px(55.))
                        .justify_start()
                        .w_full()
                        .gap(px(12.))
                        .child(icon(ico, 19., SOFT))
                        .child(
                            col()
                                .flex_1()
                                .child(label(heading, 13., WHITE))
                                .child(text(detail, 11.5, MUTED)),
                        )
                        .when(self.mode == mode, |b| b.child(icon("tick", 16., ACCENT)))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.mode = mode;
                            v.pop = None;
                            cx.notify()
                        })),
                );
            }
            cover.child(
                list.child(line()).child(
                    row()
                        .h(px(42.))
                        .px(px(11.))
                        .justify_between()
                        .child(text(
                            tr("Scan for personal data", "Поиск личных данных"),
                            13.,
                            SOFT,
                        ))
                        .child(btn("automatic").px_0().child(toggle(self.auto)).on_click(
                            cx.listener(|v, _, _, cx| {
                                v.auto = !v.auto;
                                cx.notify()
                            }),
                        )),
                ),
            )
        } else {
            cover = cover
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000088));
            let mut card = body.p(px(24.)).w(px(465.)).gap(px(11.)).child(
                row()
                    .justify_between()
                    .child(label(tr("Keyboard shortcuts", "Управление"), 20., WHITE))
                    .child(btn("help-close").child(icon("close", 16., SOFT)).on_click(
                        cx.listener(|v, _, _, cx| {
                            v.pop = None;
                            cx.notify()
                        }),
                    )),
            );
            for (caption, key) in [
                (
                    tr("Start recording", "Начать запись в редакторе"),
                    "Ctrl + R",
                ),
                (
                    tr("Start 30-second replay", "Включить буфер последних 30 с"),
                    "Ctrl + Shift + R",
                ),
                (
                    tr("Pause or resume recording", "Пауза во время захвата"),
                    "Ctrl + Shift + F8",
                ),
                (
                    tr(
                        "Stop recording or save replay",
                        "Завершить запись или сохранить повтор",
                    ),
                    "Ctrl + Shift + F9",
                ),
                (tr("Play or pause", "Пуск и пауза"), tr("Space", "Пробел")),
                (tr("Step one frame", "Перейти на соседний кадр"), "←   →"),
                (
                    tr("Set in and out points", "Начало и конец фрагмента"),
                    "I   O",
                ),
                (
                    tr("Undo and redo", "Отменить и повторить правку"),
                    "Ctrl + Z   Ctrl + Y",
                ),
                (
                    tr("Save and copy file", "Экспорт и копирование файла"),
                    "Ctrl + S   Ctrl + C",
                ),
            ] {
                card = card.child(
                    row()
                        .justify_between()
                        .child(text(caption, 13., SOFT))
                        .child(label(key, 13., WHITE)),
                );
            }
            cover.child(card.child(line()).child(text(tr("Turn on Replay before you start. Recordings are silent. Esc cancels window or region selection.", "Повтор работает после включения. RustTake записывает изображение без звука. Для отмены выбора области или окна нажмите Esc."),13.,MUTED)))
        }
    }
    fn stage(&self, w: f32, h: f32, cx: &mut Cx) -> Div {
        let hit = Hit::default();
        let f = hit.clone();
        let mut film = div()
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .rounded(px(7.))
            .overflow_hidden()
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                    if v.draw {
                        v.drag(Drag::Box, &f, e.position);
                        cx.notify();
                    }
                }),
            );
        if self.job == Job::Scan {
            film = film
                .bg(rgb(0x1f2025))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    col()
                        .items_center()
                        .gap(px(14.))
                        .child(icon("shield", 34., PALE))
                        .child(label(
                            format!(
                                "{}   {}%",
                                tr("Checking for personal data", "Ищем личные данные"),
                                self.progress
                            ),
                            16.,
                            WHITE,
                        ))
                        .child(text(
                            tr(
                                "Scanning locally with Windows OCR",
                                "Локальная проверка Windows OCR",
                            ),
                            13.,
                            MUTED,
                        ))
                        .child(
                            btn("cancel-check")
                                .bg(rgb(HOVER))
                                .child(tr("Stop", "Остановить"))
                                .on_click(
                                    cx.listener(|v, _, _, _| v.flag.store(1, Ordering::Relaxed)),
                                ),
                        ),
                );
        } else if let Some(pic) = &self.preview {
            film = film.child(img(pic.clone()).size_full()).child(track(&hit));
            if self.draw {
                film = film.cursor(CursorStyle::Crosshair);
            }
            if let Some(m) = self.movement.as_ref().filter(|m| m.drag == Drag::Box) {
                let b = m.track.get();
                film = film.child(
                    div()
                        .absolute()
                        .left(m.from.x.min(m.now.x) - b.origin.x)
                        .top(m.from.y.min(m.now.y) - b.origin.y)
                        .w((m.from.x - m.now.x).abs())
                        .h((m.from.y - m.now.y).abs())
                        .bg(rgba(0x171719d8))
                        .border_2()
                        .border_color(rgb(ACCENT)),
                );
            }
        }
        let mut stage = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .overflow_hidden();
        if !self.wide {
            stage = stage.child(
                row()
                    .flex_none()
                    .h(px(45.))
                    .px(px(19.))
                    .gap(px(9.))
                    .w_full()
                    .child(icon("file", 16., MUTED))
                    .child(label(self.clip.name.clone(), 13., SOFT))
                    .child(
                        text(format!("{} × {}", self.clip.w, self.clip.h), 12., MUTED).ml(px(4.)),
                    )
                    .child(div().flex_1())
                    .child(
                        btn("undo")
                            .w(px(30.))
                            .px_0()
                            .child(icon(
                                "undo",
                                17.,
                                if self.past.is_empty() { 0x62646c } else { SOFT },
                            ))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.undo(false);
                                cx.notify()
                            })),
                    )
                    .child(
                        btn("redo")
                            .w(px(30.))
                            .px_0()
                            .child(icon(
                                "redo",
                                17.,
                                if self.future.is_empty() {
                                    0x62646c
                                } else {
                                    SOFT
                                },
                            ))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.undo(true);
                                cx.notify()
                            })),
                    ),
            );
        }
        stage = stage.child(
            row()
                .w_full()
                .flex_1()
                .min_h_0()
                .justify_center()
                .child(film),
        );
        stage = stage.child(self.playback(cx));
        let message = if self.draw {
            Some(
                tr(
                    "Drag over the area you want to hide",
                    "Закрасьте мышью область на видео",
                )
                .to_string(),
            )
        } else {
            self.alert.as_ref().map(|a| a.0.clone())
        };
        if let Some(msg) = message {
            stage = stage.child(
                row()
                    .absolute()
                    .left(px(18.))
                    .right(px(18.))
                    .bottom(px(59.))
                    .justify_center()
                    .child(
                        text(msg, 13., if self.error { PALE } else { WHITE })
                            .bg(rgb(0x292a30))
                            .shadow_lg()
                            .border_1()
                            .border_color(rgb(0x45464c))
                            .px(px(15.))
                            .py(px(8.))
                            .rounded(px(8.)),
                    ),
            );
        }
        stage
    }
    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Cx) {
        let key = &ev.keystroke;
        if key.key == "escape" {
            self.pop = None;
            self.wide = false;
            self.draw = false;
            self.movement = None;
            self.player = None;
            if matches!(self.job, Job::Save | Job::Scan) {
                self.flag.store(1, Ordering::Relaxed);
            }
            cx.notify();
            return;
        }
        if self.pop.is_some() || self.job != Job::None {
            return;
        }
        if key.modifiers.control {
            match key.key.as_str() {
                "r" | "к" => self.record(key.modifiers.shift, window),
                "z" | "я" => self.undo(key.modifiers.shift),
                "y" | "н" => self.undo(true),
                "s" | "ы" => self.save(false),
                "c" | "с" => self.save(true),
                _ => return,
            }
        } else {
            match key.key.as_str() {
                "space" => self.play(),
                "left" => self.step(false),
                "right" => self.step(true),
                "i" | "ш" => self.set_edge(true),
                "o" | "щ" => self.set_edge(false),
                "f" | "а" => self.wide = !self.wide,
                _ => return,
            }
        }
        cx.notify();
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let compact = w < 1050.;
        let rail = if self.wide {
            0.
        } else if compact {
            269.
        } else {
            302.
        };
        let lower = if self.wide {
            0.
        } else if h < 665. {
            119.
        } else {
            152.
        };
        let sw = (w - rail - 54.).max(40.);
        let sh = (h - lower - if self.wide { 85. } else { 181. }).max(40.);
        let ratio = self.clip.w as f32 / self.clip.h as f32;
        let fw = sw.min(sh * ratio).floor().max(2.);
        let fh = (fw / ratio).round().max(2.);
        let scale = window.scale_factor().min(1.7);
        let (pw, ph) = fit(
            self.clip.w,
            self.clip.h,
            ((fw.max(fh) * scale) as u32).clamp(128, 1440),
        );
        self.update_art(pw, ph, window);
        let mut root = col()
            .id("rusttake")
            .size_full()
            .relative()
            .overflow_hidden()
            .text_color(rgb(WHITE))
            .bg(rgb(BASE))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|v, e, w, cx| v.key(e, w, cx)))
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, _, cx| {
                if v.movement.is_some() {
                    v.slide(e.position);
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, e: &MouseUpEvent, _, cx| {
                    if v.movement.is_some() {
                        v.release(e.position);
                        cx.notify()
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|v, e: &MouseUpEvent, _, cx| {
                    if v.movement.is_some() {
                        v.release(e.position);
                        cx.notify()
                    }
                }),
            );
        if !self.wide {
            root = root.child(self.top(cx, compact));
        }
        let mut workspace = row().w_full().flex_1().min_h_0().child(
            col()
                .h_full()
                .flex_1()
                .min_w_0()
                .child(self.stage(fw, fh, cx).flex_1().min_h_0())
                .when(!self.wide, |d| d.child(self.timeline(lower, w - rail, cx))),
        );
        if !self.wide {
            workspace = workspace.child(self.panel(rail, h, cx));
        }
        root = root.child(workspace);
        if let Some(p) = self.pop {
            root = root.child(self.popup(p, compact, cx));
        }
        if self.job == Job::Save {
            root = root.child(
                row()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .justify_center()
                    .bg(rgba(0x08090bb8))
                    .child(
                        col()
                            .w(px(390.))
                            .p(px(24.))
                            .gap(px(18.))
                            .bg(rgb(PANEL))
                            .border_1()
                            .border_color(rgb(LINE))
                            .rounded(px(14.))
                            .shadow_lg()
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(
                                        if self.pass <= 1 {
                                            tr("Export", "Экспорт")
                                        } else {
                                            tr("Fitting the file size limit", "Подбираем размер")
                                        },
                                        18.,
                                        WHITE,
                                    ))
                                    .child(label(format!("{}%", self.progress), 16., PALE)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(5.))
                                    .rounded_full()
                                    .bg(rgb(HOVER))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(self.progress as f32 / 100.))
                                            .bg(rgb(ACCENT))
                                            .rounded_full(),
                                    ),
                            )
                            .child(
                                row()
                                    .justify_between()
                                    .child(text(
                                        format!(
                                            "{}    {} {}",
                                            self.opt.format.extension().to_uppercase(),
                                            tr("Pass", "Проход"),
                                            self.pass
                                        ),
                                        13.,
                                        MUTED,
                                    ))
                                    .child(
                                        btn("cancel-save")
                                            .bg(rgb(RAISED))
                                            .child(tr("Cancel", "Отмена"))
                                            .on_click(cx.listener(|v, _, _, _| {
                                                v.flag.store(1, Ordering::Relaxed)
                                            })),
                                    ),
                            ),
                    ),
            );
        }
        root
    }
}
