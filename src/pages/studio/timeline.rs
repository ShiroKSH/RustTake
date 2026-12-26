use super::*;
impl Editor {
    pub(super) fn set_edge(&mut self, front: bool) {
        if self.job != Job::None {
            return;
        }
        self.player = None;
        self.change();
        if front {
            self.edit.start = self.ms.min(self.edit.end - 1);
        } else {
            self.edit.end = (self.ms + 1)
                .max(self.edit.start + 1)
                .min(self.clip.duration);
        }
        self.strip_dirty = true;
    }
    pub(super) fn drag(&mut self, what: Drag, track: &Hit, point: Pos) {
        if self.job != Job::None {
            return;
        }
        self.player = None;
        if !matches!(what, Drag::Seek | Drag::Box) {
            self.change();
        }
        self.movement = Some(Motion {
            drag: what,
            track: track.clone(),
            from: point,
            now: point,
        });
        self.slide(point);
    }
    pub(super) fn slide(&mut self, point: Pos) {
        let Some(m) = self.movement.as_mut() else {
            return;
        };
        let b = m.track.get();
        m.now = point;
        let f = fraction(b, point.x);
        let ms = (self.clip.duration as f32 * f).round() as u32;
        let gap = self.clip.duration.min(100);
        match m.drag {
            Drag::Pad => self.edit.style.pad = (f * 22.).round() as u32,
            Drag::Radius => self.edit.style.radius = (f * 56.).round() as u32,
            Drag::Shadow => self.edit.style.shadow = (f * 100.).round() as u32,
            Drag::Zoom => self.edit.style.zoom = 100 + (f * 150.).round() as u32,
            Drag::Cursor => self.edit.style.cursor = (f * 240.).round() as u32,
            Drag::Start => {
                self.edit.start = ms.min(self.edit.end.saturating_sub(gap));
                self.ms = self.edit.start;
            }
            Drag::End => {
                self.edit.end = ms.max(self.edit.start + gap).min(self.clip.duration);
                self.ms = self.edit.end - 1;
            }
            Drag::Seek => self.ms = ms.clamp(self.edit.start, self.edit.end - 1),
            Drag::Box => return,
        }
        self.redraw = true;
    }
    pub(super) fn release(&mut self, p: Pos) {
        self.slide(p);
        let Some(m) = self.movement.take() else {
            return;
        };
        if m.drag == Drag::Box {
            let bounds = m.track.get();
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let view = render::view(&self.clip, &self.edit, self.ms, w as u32, h as u32);
            let convert = |p: Pos| {
                view.to_source(
                    f32::from(p.x - bounds.origin.x),
                    f32::from(p.y - bounds.origin.y),
                )
            };
            let area = Area::between(convert(m.from), convert(m.now));
            if area.w > 0.004 && area.h > 0.004 {
                self.change();
                self.edit.covers.push(Cover {
                    area,
                    start: 0,
                    end: self.clip.duration,
                    label: tr("Manual", "Вручную"),
                    enabled: true,
                });
                self.mask_page = (self.edit.covers.len() - 1) / 5;
                self.draw = false;
                self.strip_dirty = true;
            }
        } else if matches!(m.drag, Drag::Start | Drag::End | Drag::Zoom | Drag::Cursor) {
            self.strip_dirty = true
        }
    }
    pub(super) fn playback(&self, cx: &mut Cx) -> Div {
        let running = self.player.is_some();
        let is_short = self.edit.start != 0 || self.edit.end != self.clip.duration;
        row()
            .h(px(56.))
            .px(px(20.))
            .flex_none()
            .w_full()
            .justify_between()
            .child(
                row()
                    .flex_1()
                    .gap(px(7.))
                    .child(text(stamp(self.ms), 13., WHITE).font_family("Consolas"))
                    .child(text("/", 13., 0x676972))
                    .child(text(stamp(self.clip.duration), 13., MUTED).font_family("Consolas")),
            )
            .child(
                row()
                    .gap(px(10.))
                    .child(
                        btn("previous")
                            .w(px(32.))
                            .px_0()
                            .child(icon("prev", 16., SOFT))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.step(false);
                                cx.notify()
                            })),
                    )
                    .child(
                        btn("play")
                            .size(px(36.))
                            .px_0()
                            .rounded_full()
                            .bg(rgb(WHITE))
                            .hover(|b| b.bg(rgb(0xffc7ad)))
                            .child(icon(if running { "pause" } else { "play" }, 18., 0x171719))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.play();
                                cx.notify()
                            })),
                    )
                    .child(
                        btn("next")
                            .w(px(32.))
                            .px_0()
                            .child(icon("next", 16., SOFT))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.step(true);
                                cx.notify()
                            })),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .justify_end()
                    .gap(px(7.))
                    .when(is_short, |r| {
                        r.child(
                            btn("uncut")
                                .px(px(6.))
                                .child(icon("reset", 14., PALE))
                                .child(text(tr("Reset", "Сброс"), 12., PALE))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.change();
                                    v.edit.start = 0;
                                    v.edit.end = v.clip.duration;
                                    v.strip_dirty = true;
                                    cx.notify()
                                })),
                        )
                    })
                    .child(
                        btn("speed")
                            .h(px(26.))
                            .px(px(8.))
                            .bg(rgb(RAISED))
                            .child(format!("{}×", self.edit.speed))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.player = None;
                                v.change();
                                v.edit.speed = if v.edit.speed == 1. {
                                    1.5
                                } else if v.edit.speed == 1.5 {
                                    2.
                                } else if v.edit.speed == 2. {
                                    0.5
                                } else {
                                    1.
                                };
                                cx.notify()
                            })),
                    )
                    .child(
                        btn("widescreen")
                            .w(px(28.))
                            .px_0()
                            .child(icon(
                                if self.wide { "contract" } else { "expand" },
                                16.,
                                SOFT,
                            ))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.wide = !v.wide;
                                cx.notify()
                            })),
                    ),
            )
    }
    pub(super) fn timeline(&self, h: f32, w: f32, cx: &mut Cx) -> Div {
        let tw = w - 52.;
        let full = self.clip.duration as f32;
        let x = |ms: u32| tw * ms as f32 / full;
        let start = x(self.edit.start);
        let end = x(self.edit.end);
        let pos = x(self.ms);
        let hit = Hit::default();
        let seek = hit.clone();
        let mut ruler = div().h(px(25.)).w_full().relative();
        let count = if self.clip.duration == 8000 {
            8
        } else {
            (tw / 90.).round() as u32
        };
        for i in 0..=count * 4 {
            let v = i as f32 / (count * 4) as f32;
            let ms = (full * v) as u32;
            if i % 4 == 0 {
                let s = if full >= 60000. {
                    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
                } else if ms % 1000 < 50 {
                    format!("{}{}", ms / 1000, tr("s", "с"))
                } else {
                    format!("{:.1}{}", ms as f32 / 1000., tr("s", "с"))
                };
                ruler = ruler.child(
                    text(s, 11., MUTED)
                        .absolute()
                        .top(px(0.))
                        .left(px((tw * v - 12.).clamp(-12., tw - 30.)))
                        .w(px(36.))
                        .text_center()
                        .font_family("Consolas"),
                );
            } else {
                ruler = ruler.child(
                    div()
                        .absolute()
                        .left(px(tw * v))
                        .top(px(6.))
                        .w(px(1.))
                        .h(px(5.))
                        .bg(rgb(0x50515a)),
                );
            }
        }
        let mut tiles = row()
            .flex_none()
            .relative()
            .w_full()
            .h(px(h - 85.))
            .rounded(px(5.))
            .overflow_hidden()
            .bg(rgb(BASE));
        if self.job != Job::Scan {
            for tile in &self.strip {
                tiles = tiles.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .border_r_1()
                        .border_color(rgba(0x17182088))
                        .child(img(tile.clone()).size_full().object_fit(ObjectFit::Cover)),
                );
            }
        }
        tiles = tiles
            .child(div().absolute().inset_0().bg(rgba(0x08090821)))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(start))
                    .bg(rgba(0x171821c8)),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .bottom_0()
                    .w(px(tw - end))
                    .bg(rgba(0x171821c8)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(start))
                    .top_0()
                    .bottom_0()
                    .w(px(end - start))
                    .border_y_2()
                    .border_color(rgb(ACCENT)),
            );
        let mut timeline = col()
            .relative()
            .w_full()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                    v.drag(Drag::Seek, &seek, e.position);
                    cx.notify()
                }),
            )
            .child(ruler)
            .child(tiles)
            .child(track(&hit));
        for (i, u, what) in [(0usize, start - 3., Drag::Start), (1, end - 8., Drag::End)] {
            let handle = hit.clone();
            timeline = timeline.child(
                row()
                    .id(("trim", i))
                    .absolute()
                    .left(px(u))
                    .w(px(11.))
                    .rounded(px(3.))
                    .top(px(25.))
                    .bottom_0()
                    .justify_center()
                    .bg(rgb(ACCENT))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .child(div().h(px(17.)).w(px(2.)).rounded_full().bg(rgb(0x602927)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            v.drag(what, &handle, e.position);
                            cx.notify()
                        }),
                    ),
            );
        }
        let mut marks = div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(5.))
            .bottom(px(-9.));
        let mut last = -15.;
        for c in self.clip.clicks(0, self.clip.duration) {
            let p = x(c.ms);
            if p - last > 10. {
                marks = marks.child(
                    div()
                        .absolute()
                        .left(px(p - 3.))
                        .h(px(4.))
                        .w(px(7.))
                        .rounded(px(1.))
                        .bg(rgb(PALE)),
                );
                last = p;
            }
        }
        timeline = timeline.child(marks).child(
            col()
                .absolute()
                .left(px(pos - 5.))
                .top(px(15.))
                .bottom(px(-10.))
                .items_center()
                .w(px(10.))
                .child(div().w(px(10.)).h(px(9.)).rounded(px(2.)).bg(rgb(WHITE)))
                .child(div().w(px(2.)).flex_1().bg(rgb(WHITE)).shadow_sm()),
        );
        let mut head = row()
            .h(px(38.))
            .w_full()
            .gap(px(7.))
            .child(icon("cut", 15., MUTED))
            .child(label(tr("Trim", "Обрезка"), 12.5, SOFT));
        for (front, k) in [
            (true, tr("In   I", "Начало   I")),
            (false, tr("Out   O", "Конец   O")),
        ] {
            head = head.child(
                btn(k)
                    .h(px(24.))
                    .px(px(8.))
                    .child(text(k, 11.5, MUTED))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.set_edge(front);
                        cx.notify()
                    })),
            );
        }
        head = head
            .child(div().flex_1())
            .child(text(tr("Selection", "Фрагмент"), 12., MUTED))
            .child(text(stamp(self.edit.length()), 12., WHITE).font_family("Consolas"));
        col()
            .h(px(h))
            .w_full()
            .flex_none()
            .px(px(26.))
            .border_t_1()
            .border_color(rgb(LINE))
            .bg(rgb(0x191a1e))
            .child(head)
            .child(timeline)
    }
}
