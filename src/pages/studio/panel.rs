use super::*;
impl Editor {
    fn section(&self, ico: &str, caption: &str) -> Div {
        row()
            .gap(px(8.))
            .child(icon(ico, 16., SOFT))
            .child(label(caption.to_owned(), 14., WHITE))
    }
    fn slider(
        &self,
        id: &'static str,
        val: u32,
        range: (u32, u32),
        suffix: &str,
        drag: Drag,
        cx: &mut Cx,
    ) -> Div {
        let frac = (val - range.0) as f32 / (range.1 - range.0) as f32;
        let hit = Hit::default();
        let f = hit.clone();
        let track_area = row()
            .id(id)
            .relative()
            .h(px(22.))
            .w_full()
            .cursor_pointer()
            .child(
                div()
                    .h(px(4.))
                    .rounded_full()
                    .w_full()
                    .bg(rgb(0x41434c))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(relative(frac))
                            .bg(rgb(ACCENT)),
                    ),
            )
            .child(
                row()
                    .absolute()
                    .left(relative(frac))
                    .ml(px(-5.))
                    .top(px(5.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(rgb(WHITE))
                    .shadow_md(),
            )
            .child(track(&hit))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                    v.drag(drag, &f, e.position);
                    cx.notify()
                }),
            );
        row()
            .w_full()
            .gap(px(10.))
            .h(px(37.))
            .flex_none()
            .child(text(id, 12.5, SOFT).w(px(76.)).flex_none())
            .child(div().flex_1().child(track_area))
            .child(
                row()
                    .w(px(53.))
                    .h(px(25.))
                    .bg(rgb(RAISED))
                    .rounded(px(5.))
                    .justify_center()
                    .child(text(format!("{val}{suffix}"), 12., WHITE)),
            )
    }
    fn check(
        &self,
        id: &'static str,
        on: bool,
        action: fn(&mut Editor),
        cx: &mut Cx,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .justify_between()
            .cursor_pointer()
            .flex_none()
            .h(px(34.))
            .w_full()
            .child(text(id, 13., SOFT))
            .child(toggle(on))
            .on_click(cx.listener(move |v, _, _, cx| {
                action(v);
                cx.notify()
            }))
    }
    fn styling(&self, width: f32, cx: &mut Cx) -> Div {
        let s = &self.edit.style;
        let cell = (width - 39. - 3. * 7.) / 4.;
        let mut choices = col().gap(px(7.)).flex_none().mb(px(10.)).mt(px(12.));
        for n in 0..2 {
            let mut r = row().gap(px(7.));
            for (i, thumb) in self.swatches.iter().enumerate().skip(n * 4).take(4) {
                let active = i == s.theme;
                let image = div()
                    .size_full()
                    .rounded(px(5.))
                    .overflow_hidden()
                    .child(img(thumb.clone()).size_full().object_fit(ObjectFit::Cover));
                r = r.child(
                    row()
                        .id(("theme", i))
                        .w(px(cell))
                        .h(px(cell * 0.68))
                        .relative()
                        .p(px(2.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(if active { rgb(ACCENT) } else { rgb(PANEL) })
                        .cursor_pointer()
                        .hover(|b| b.border_color(rgb(MUTED)))
                        .child(image)
                        .when(active, |b| {
                            b.child(
                                row()
                                    .absolute()
                                    .right(px(6.))
                                    .bottom(px(6.))
                                    .justify_center()
                                    .size(px(15.))
                                    .rounded_full()
                                    .bg(rgb(0x191b21))
                                    .child(icon("tick", 11., WHITE)),
                            )
                        })
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.change();
                            v.edit.style.theme = i;
                            cx.notify()
                        })),
                );
            }
            choices = choices.child(r);
        }
        let section = row()
            .w_full()
            .justify_between()
            .child(self.section("palette", tr("Background", "Фон")))
            .child(
                btn("clear-style")
                    .h(px(22.))
                    .px(px(4.))
                    .child(icon("reset", 14., MUTED))
                    .child(text(tr("Reset", "Сбросить"), 11.5, MUTED))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.change();
                        v.edit.style = Style::default();
                        v.strip_dirty = true;
                        cx.notify()
                    })),
            );
        col()
            .child(section)
            .child(choices)
            .child(self.slider(tr("Padding", "Отступ"), s.pad, (0, 22), "%", Drag::Pad, cx))
            .child(self.slider(
                tr("Corners", "Радиус"),
                s.radius,
                (0, 56),
                " px",
                Drag::Radius,
                cx,
            ))
            .child(self.slider(
                tr("Shadow", "Тень"),
                s.shadow,
                (0, 100),
                "%",
                Drag::Shadow,
                cx,
            ))
            .child(line().my(px(14.)))
            .child(
                self.section("cursor", tr("Cursor and clicks", "Курсор и клики"))
                    .mb(px(9.)),
            )
            .child(self.check(
                tr("Show cursor", "Показывать курсор"),
                s.cursor > 0,
                |v| {
                    v.change();
                    let s = &mut v.edit.style;
                    s.cursor = if s.cursor == 0 { 125 } else { 0 };
                    v.strip_dirty = true;
                },
                cx,
            ))
            .when(s.cursor > 0, |d| {
                d.child(self.slider(
                    tr("Size", "Размер"),
                    s.cursor,
                    (0, 240),
                    "%",
                    Drag::Cursor,
                    cx,
                ))
            })
            .child(self.check(
                tr("Highlight clicks", "Подсветка нажатий"),
                s.ripple,
                |v| {
                    v.change();
                    v.edit.style.ripple = !v.edit.style.ripple;
                    v.strip_dirty = true;
                },
                cx,
            ))
            .child(line().my(px(14.)))
            .child(
                row()
                    .justify_between()
                    .child(self.section("zoom", tr("Auto zoom", "Автозум")))
                    .child(
                        btn("zoom")
                            .px_0()
                            .child(toggle(s.zoom > 100))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.change();
                                let s = &mut v.edit.style;
                                s.zoom = if s.zoom > 100 { 100 } else { 155 };
                                v.strip_dirty = true;
                                cx.notify()
                            })),
                    ),
            )
            .when(s.zoom > 100, |d| {
                d.child(self.slider(
                    tr("Zoom", "Масштаб"),
                    s.zoom,
                    (100, 250),
                    "%",
                    Drag::Zoom,
                    cx,
                ))
                .child(self.check(
                    tr("Follow between clicks", "Следовать без кликов"),
                    s.follow,
                    |v| {
                        v.change();
                        v.edit.style.follow = !v.edit.style.follow;
                        v.strip_dirty = true;
                    },
                    cx,
                ))
            })
    }
    fn masking(&self, cx: &mut Cx) -> Div {
        let total = self.edit.covers.len();
        let pages = total.div_ceil(5);
        let page = self.mask_page.min(pages.saturating_sub(1));
        let mut body = col()
            .gap(px(10.))
            .child(self.section("shield", tr("Personal data", "Личные данные")))
            .child(text(
                tr("Scan locally for emails, passwords and tokens. Review masks before sharing.", "Поиск почты, паролей и токенов на устройстве. Проверьте маски перед отправкой."),
                13.,
                MUTED,
            ))
            .child(self.check(
                tr("Scan after recording", "Проверять после записи"),
                self.auto,
                |v| v.auto = !v.auto,
                cx,
            ))
            .child(
                btn("deepscan")
                    .bg(rgb(RAISED))
                    .w_full()
                    .h(px(37.))
                    .child(tr("Scan all frames", "Проверить все кадры"))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.scan(true);
                        cx.notify()
                    })),
            )
            .child(
                btn("add")
                    .border_1()
                    .border_color(rgb(if self.draw { ACCENT } else { LINE }))
                    .w_full()
                    .h(px(37.))
                    .child(icon(if self.draw { "close" } else { "plus" }, 16., SOFT))
                    .child(if self.draw {
                        tr("Cancel selection", "Отменить выделение")
                    } else {
                        tr("Add mask", "Добавить маску")
                    })
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.draw = !v.draw;
                        v.player = None;
                        cx.notify()
                    })),
            )
            .child(line().my(px(5.)))
            .child(label(format!("{}   {total}", tr("Masks", tr("Masks", "Маски"))), 14., WHITE));
        if self.job == Job::Scan {
            return body.child(text(
                format!("{}   {}%", tr("Scanning", "Проверка"), self.progress),
                13.,
                PALE,
            ));
        }
        if total == 0 {
            body = body.child(text(
                tr(
                    "A manual mask hides the selected area for the entire clip.",
                    "Ручная маска закрывает выбранную область на протяжении всего ролика.",
                ),
                12.5,
                MUTED,
            ))
        }
        for (i, c) in self.edit.covers.iter().enumerate().skip(page * 5).take(5) {
            body = body.child(
                row()
                    .justify_between()
                    .h(px(39.))
                    .gap(px(6.))
                    .child(
                        btn(("mask", i))
                            .flex_1()
                            .px(px(6.))
                            .justify_start()
                            .child(
                                col()
                                    .child(label(
                                        c.label,
                                        12.,
                                        if c.enabled { WHITE } else { MUTED },
                                    ))
                                    .child(text(
                                        format!("{}   {}", stamp(c.start), stamp(c.end)),
                                        11.,
                                        MUTED,
                                    )),
                            )
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.player = None;
                                let c = &v.edit.covers[i];
                                v.ms = ((c.start + c.end) / 2).clamp(v.edit.start, v.edit.end - 1);
                                v.redraw = true;
                                cx.notify()
                            })),
                    )
                    .child(
                        btn(("show-mask", i))
                            .px_0()
                            .child(toggle(c.enabled))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.change();
                                v.edit.covers[i].enabled = !v.edit.covers[i].enabled;
                                v.strip_dirty = true;
                                cx.notify()
                            })),
                    )
                    .child(
                        btn(("remove-mask", i))
                            .px(px(4.))
                            .child(icon("close", 14., MUTED))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.change();
                                v.edit.covers.remove(i);
                                v.strip_dirty = true;
                                v.mask_page =
                                    v.mask_page.min(v.edit.covers.len().saturating_sub(1) / 5);
                                cx.notify()
                            })),
                    ),
            );
        }
        if pages > 1 {
            body = body.child(
                row()
                    .justify_between()
                    .child(
                        btn("last-mask")
                            .child(tr("Back", "Назад"))
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.mask_page = v.mask_page.saturating_sub(1);
                                cx.notify()
                            })),
                    )
                    .child(text(format!("{} / {}", page + 1, pages), 12., MUTED))
                    .child(
                        btn("next-mask")
                            .child(tr("Next", "Далее"))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.mask_page = (page + 1).min(pages - 1);
                                cx.notify()
                            })),
                    ),
            );
        }
        body
    }
    fn choices(
        &self,
        title: &'static str,
        choices: &[(&'static str, u32)],
        current: u32,
        set: fn(&mut Options, u32),
        cx: &mut Cx,
    ) -> Div {
        let mut line = row()
            .w_full()
            .h(px(34.))
            .bg(rgb(BASE))
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(8.));
        for &(name, val) in choices {
            line = line.child(
                btn((title, val))
                    .h_full()
                    .flex_1()
                    .px(px(2.))
                    .rounded(px(5.))
                    .text_size(px(12.))
                    .text_color(rgb(if current == val { WHITE } else { MUTED }))
                    .when(current == val, |d| d.bg(rgb(HOVER)))
                    .child(name)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        set(&mut v.opt, val);
                        v.last = None;
                        v.info.clear();
                        cx.notify()
                    })),
            );
        }
        col()
            .gap(px(7.))
            .child(label(title, 12.5, SOFT))
            .child(line)
    }
    fn output(&self, cx: &mut Cx) -> Div {
        let opt = self.opt;
        let (w, h) = fit(self.clip.w, self.clip.h, opt.side);
        let mut body = col()
            .gap(px(14.))
            .child(
                row()
                    .justify_between()
                    .child(self.section("export", tr("Export", "Экспорт")))
                    .child(text(stamp(self.edit.length()), 12., MUTED)),
            )
            .child(self.choices(
                tr("Format", "Формат"),
                &[("MP4", 0), ("GIF", 1)],
                u32::from(opt.format == Format::Gif),
                |o, k| {
                    o.format = if k == 0 { Format::Mp4 } else { Format::Gif };
                    o.fps = if k == 0 { 24 } else { 15 };
                },
                cx,
            ))
            .child(self.choices(
                tr("Longest side, px", "Длинная сторона, px"),
                &[("640", 640), ("960", 960), ("1280", 1280), ("1920", 1920)],
                opt.side,
                |o, k| o.side = k,
                cx,
            ))
            .child(self.choices(
                tr("Frames per second", "Кадров в секунду"),
                &[("10", 10), ("15", 15), ("20", 20), ("24", 24), ("30", 30)],
                opt.fps,
                |o, k| o.fps = k,
                cx,
            ))
            .child(self.choices(
                tr("File size limit, MB", "Лимит, МБ"),
                &[
                    ("1", 1),
                    ("5", 5),
                    ("10", 10),
                    ("25", 25),
                    ("50", 50),
                    (tr("Off", "Нет"), 0),
                ],
                opt.mb,
                |o, k| o.mb = k,
                cx,
            ))
            .child(
                row()
                    .justify_between()
                    .child(text(format!("{w} × {h}"), 13., WHITE))
                    .child(
                        row()
                            .gap(px(3.))
                            .child(
                                btn("mb-minus")
                                    .px(px(5.))
                                    .child(icon("minus", 14., SOFT))
                                    .on_click(cx.listener(|v, _, _, cx| {
                                        v.opt.mb = v.opt.mb.saturating_sub(1);
                                        v.last = None;
                                        v.info.clear();
                                        cx.notify()
                                    })),
                            )
                            .child(label(
                                if opt.mb == 0 {
                                    tr("No limit", "Без лимита").into()
                                } else {
                                    format!("{} {}", opt.mb, tr("MB", "МБ"))
                                },
                                12.,
                                SOFT,
                            ))
                            .child(
                                btn("mb-plus")
                                    .px(px(5.))
                                    .child(icon("plus", 14., SOFT))
                                    .on_click(cx.listener(|v, _, _, cx| {
                                        v.opt.mb = (v.opt.mb + 1).min(999);
                                        v.last = None;
                                        v.info.clear();
                                        cx.notify()
                                    })),
                            ),
                    ),
            )
            .child(text(
                if opt.mb == 0 {
                    tr("The longest side sets the maximum output resolution.", "Исходный размер ограничен выбранным разрешением.")
                } else {
                    tr("RustTake can lower the bitrate, resolution or frame rate to fit your limit.", "При необходимости RustTake снизит битрейт, разрешение или частоту кадров.")
                },
                12.,
                MUTED,
            ))
            .child(
                hot("save-as")
                    .w_full()
                    .h(px(38.))
                    .child(icon("export", 16., 0x221811))
                    .child(tr("Save as…", "Сохранить как…"))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.save(false);
                        cx.notify()
                    })),
            )
            .child(
                btn("copy-file")
                    .w_full()
                    .h(px(36.))
                    .bg(rgb(RAISED))
                    .child(icon("copy", 16., SOFT))
                    .child(tr("Copy file", "Копировать файл"))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.save(true);
                        cx.notify()
                    })),
            );
        if !self.info.is_empty() {
            body = body.child(text(
                self.info.clone(),
                13.,
                if self.error { PALE } else { LIME },
            ))
        }
        if let Some(path) = &self.last {
            let p = path.clone();
            body = body.child(
                btn("reveal")
                    .child(icon("folder", 16., MUTED))
                    .child(tr("Show in folder", "Показать в папке"))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Err(e) = files::reveal(&p) {
                            v.fail(e.to_string())
                        }
                        cx.notify()
                    })),
            );
        }
        body
    }
    pub(super) fn panel(&self, width: f32, _height: f32, cx: &mut Cx) -> Div {
        let mut tabs = row()
            .flex_none()
            .w_full()
            .px(px(16.))
            .py(px(15.))
            .gap(px(4.));
        for (tab, id, key) in [
            (Tab::Style, tr("Style", "Стиль"), "style"),
            (Tab::Privacy, tr("Masks", "Маски"), "shield"),
            (Tab::Export, tr("File", "Файл"), "export"),
        ] {
            let active = self.tab == tab;
            let col = if active { WHITE } else { MUTED };
            tabs = tabs.child(
                btn(id)
                    .flex_1()
                    .gap(px(6.))
                    .px(px(4.))
                    .text_size(px(12.5))
                    .text_color(rgb(col))
                    .when(active, |d| d.bg(rgb(0x323339)))
                    .child(icon(key, 15., if active { PALE } else { MUTED }))
                    .child(id)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.switch(tab);
                        cx.notify()
                    })),
            );
        }
        let inspector = match self.tab {
            Tab::Style => self.styling(width, cx),
            Tab::Privacy => self.masking(cx),
            Tab::Export => self.output(cx),
        };
        col()
            .w(px(width))
            .h_full()
            .flex_none()
            .border_l_1()
            .border_color(rgb(LINE))
            .bg(rgb(PANEL))
            .child(tabs)
            .child(line())
            .child(
                div()
                    .id(match self.tab {
                        Tab::Style => "styles",
                        Tab::Privacy => "masks",
                        Tab::Export => "output",
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(19.))
                    .pt(px(16.))
                    .pb(px(18.))
                    .child(inspector),
            )
    }
}
