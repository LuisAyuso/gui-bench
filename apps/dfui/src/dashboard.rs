//! The app scenario: a sidebar with nav, a top bar with the search, the live switch and the export
//! menu, and one scroll container with the page of the active nav item (`dashboard.rs`). Each
//! concern is a `Store` and only the views that read it rebuild when it changes: the nav item
//! rebuilds the sidebar, the title and the page; the query rebuilds the search field, the filters
//! and the orders; the live tick, which a timer thread changes, the metric values and the spinner.

use std::time::Duration;

use dfui::taffy::{AlignItems, JustifyContent, Style};
use dfui::widgets::{
    Styled, button, checkbox, column, container, popup, progress, row, scroll, segmented, spacer,
    spinner, stateful, text, text_input, toggle,
};
use std::rc::Rc;

use dfui::{Color, Element, Font, Handle, PaintCx, Rect, Shadow, Store, Widget};

use crate::c;
use crate::spec::{self, Order, Page, Status};

/// What the orders table shows: the search, the status filters and the sort.
pub struct Query {
    count: usize,
    /// The orders in the order the table shows them.
    orders: Vec<Order>,
    search: String,
    shown: [bool; 4],
    sorted: bool,
}

#[derive(Default)]
pub struct Live {
    on: bool,
    tick: u64,
}

/// The chart's series and compare switch, shared by the chart and the filters card.
#[derive(Default)]
pub struct Chart {
    segment: usize,
    compare: bool,
}

/// The app's state, one store per concern; they outlive the views, so the app owns them.
pub struct Stores {
    live: Store<Live>,
    chart: Store<Chart>,
    nav: Store<usize>,
    query: Store<Query>,
}

impl Stores {
    pub fn new(count: usize) -> Self {
        Stores {
            live: Store::new(Live::default()),
            chart: Store::new(Chart::default()),
            nav: Store::new(0),
            query: Store::new(Query {
                count,
                orders: spec::orders(count),
                search: String::new(),
                shown: [true; 4],
                sorted: false,
            }),
        }
    }
}

impl Query {
    fn sort(&mut self, sorted: bool) {
        if sorted != self.sorted {
            self.sorted = sorted;
            self.orders = spec::arranged(spec::orders(self.count), sorted);
        }
    }
}

pub fn view(count: usize, st: &Stores) -> Element {
    let messages = Rc::new(spec::messages(count));
    let (nav, query, live, chart) = (
        st.nav.clone(),
        st.query.clone(),
        st.live.clone(),
        st.chart.clone(),
    );
    let content = st
        .nav
        .view(move |&i| {
            let page = match spec::page(i) {
                Page::Overview => overview(&query, &live, &chart),
                Page::Messages => messages_page(&messages),
                Page::Empty => column([text(spec::EMPTY_LABEL)
                    .size(spec::FONT_SIZE)
                    .color(c(spec::MUTED))
                    .into()])
                .align(AlignItems::CENTER)
                .padding_top(spec::EMPTY_TOP - spec::CONTENT_PADDING)
                .into(),
            };
            scroll(column([page]).padding(spec::CONTENT_PADDING).fill_width()).fill()
        })
        .fill();
    let n = nav.clone();
    row([
        nav.view(move |&i| sidebar(i, &n)).shrink(0.0).into(),
        column([topbar(st), content.into()]).fill().into(),
    ])
    .fill()
    .into()
}

fn card_shadow() -> Shadow {
    shadow(spec::SHADOW_CARD)
}

fn shadow(s: spec::Shadow) -> Shadow {
    Shadow {
        color: c(s.color).alpha(s.alpha),
        offset: (s.x, s.y),
        blur: s.blur,
    }
}

fn label(s: impl Into<String>, size: f32, color: u32) -> dfui::widgets::Label {
    text(s).size(size).color(c(color)).max_lines(1)
}

fn bold(s: impl Into<String>, size: f32, color: u32) -> dfui::widgets::Label {
    label(s, size, color).font(Font::BOLD)
}

fn gap(w: f32) -> Element {
    spacer().width(w).shrink(0.0).into()
}

fn vgap(h: f32) -> Element {
    spacer().height(h).shrink(0.0).into()
}

/// A circle of `size` in `color` with white initials.
fn avatar(initials: &str, size: f32, font: f32, color: u32) -> Element {
    container(bold(initials, font, spec::PRIMARY_TEXT))
        .bg(c(color))
        .radius(size / 2.0)
        .width(size)
        .height(size)
        .shrink(0.0)
        .align(AlignItems::CENTER)
        .justify(JustifyContent::CENTER)
        .into()
}

/// A pill of `height` with `pad` across.
fn pill(s: &str, (bg, fg): (u32, u32), height: f32, pad: f32) -> Element {
    container(bold(s, 12.0, fg))
        .bg(c(bg))
        .radius(height / 2.0)
        .height(height)
        .padding_xy(pad, 0.0)
        .align(AlignItems::CENTER)
        .into()
}

fn sidebar(active: usize, nav: &Store<usize>) -> Element {
    let brand = row([
        container(spacer())
            .bg(c(spec::LOGO))
            .radius(spec::LOGO_RADIUS)
            .width(spec::LOGO_SIZE)
            .height(spec::LOGO_SIZE)
            .into(),
        bold(spec::APP_NAME, spec::TITLE_FONT, spec::PRIMARY_TEXT).into(),
    ])
    .gap(12.0)
    .align(AlignItems::CENTER)
    .padding_left(20.0)
    .padding_top(18.0)
    .height(spec::NAV_TOP);
    let items = spec::NAV_ITEMS.iter().enumerate().map(|(i, name)| {
        let on = i == active;
        let mut inner = row([
            container(spacer())
                .bg(c(if on {
                    spec::NAV_ICON_ACTIVE
                } else {
                    spec::NAV_ICON_COLOR
                }))
                .radius(4.0)
                .width(spec::NAV_ICON)
                .height(spec::NAV_ICON)
                .into(),
            label(*name, spec::FONT_SIZE, spec::SIDEBAR_TEXT).into(),
            spacer().grow(1.0).into(),
        ])
        .gap(12.0)
        .align(AlignItems::CENTER)
        .fill_width();
        if i == spec::BADGE_ITEM {
            inner = inner.child(pill(
                &spec::BADGE_COUNT.to_string(),
                (spec::BADGE_BG, spec::PRIMARY_TEXT),
                20.0,
                7.0,
            ));
        }
        button(inner)
            .flat()
            .color(c(if on {
                spec::NAV_ACTIVE
            } else {
                spec::SIDEBAR_BG
            }))
            .radius(spec::NAV_RADIUS)
            .padding_xy(16.0, 0.0)
            .padding_right(12.0)
            .height(spec::NAV_HEIGHT)
            .fill_width()
            .on_click(nav.with(move |n| *n = i))
            .into()
    });
    let user = row([
        avatar(
            spec::USER_INITIALS,
            spec::USER_AVATAR,
            13.0,
            spec::USER_COLOR,
        ),
        column([
            label(spec::USER_NAME, 14.0, spec::PRIMARY_TEXT).into(),
            label(spec::USER_ROLE, 12.0, spec::SIDEBAR_MUTED).into(),
        ])
        .into(),
    ])
    .gap(12.0)
    .align(AlignItems::CENTER)
    .padding_left(20.0)
    .padding_top(19.0);
    column([
        brand.into(),
        column(items)
            .gap(spec::NAV_STRIDE - spec::NAV_HEIGHT)
            .padding_xy(spec::NAV_X, 0.0)
            .into(),
        spacer().grow(1.0).into(),
        container(spacer())
            .bg(c(spec::SIDEBAR_RULE))
            .height(1.0)
            .fill_width()
            .into(),
        user.height(spec::WINDOW.1 - spec::USER_RULE_Y - 1.0).into(),
    ])
    .bg(c(spec::SIDEBAR_BG))
    .width(spec::SIDEBAR_WIDTH)
    .grow(1.0)
    .into()
}

fn topbar(st: &Stores) -> Element {
    let live = &st.live;
    let export = stateful(|open: &bool, h| export(*open, h));
    let q = st.query.clone();
    let search = st.query.view(move |m| {
        text_input(m.search.clone())
            .placeholder(spec::SEARCH_PLACEHOLDER)
            .size(spec::FONT_SIZE)
            .on_change(q.set(|m, v| m.search = v))
            .width(spec::SEARCH_WIDTH)
            .height(spec::CONTROL_HEIGHT)
    });
    let title = st
        .nav
        .view(|&i| bold(spec::NAV_ITEMS[i], spec::TITLE_FONT + 4.0, spec::TEXT));
    let l = live.clone();
    let switch = live.view(move |m| {
        let l = l.clone();
        toggle(m.on)
            .on_change(move |_, on| set_live(&l, on))
            .width(spec::SWITCH_WIDTH)
            .height(spec::SWITCH_HEIGHT)
    });
    let turning = live.view(|m| {
        let mut b = container(spacer()).width(spec::SPINNER_SIZE);
        if m.on {
            b = b.child(spinner().size(spec::SPINNER_SIZE));
        }
        b
    });
    let bar = row([
        title
            .width(spec::SEARCH_X - spec::TOPBAR_TITLE_X)
            .shrink(1.0)
            .into(),
        search.into(),
        gap(spec::LIVE_X - spec::SEARCH_X - spec::SEARCH_WIDTH),
        switch.into(),
        gap(spec::SPINNER_X - spec::LIVE_X - spec::SWITCH_WIDTH),
        turning.into(),
        gap(spec::EXPORT_X - spec::SPINNER_X - spec::SPINNER_SIZE),
        export.into(),
        gap(spec::TOPBAR_AVATAR_X - spec::EXPORT_X - spec::EXPORT_WIDTH),
        avatar(spec::USER_INITIALS, 36.0, 13.0, spec::USER_COLOR),
    ])
    .align(AlignItems::CENTER)
    .padding_left(spec::TOPBAR_TITLE_X - spec::SIDEBAR_WIDTH)
    .height(spec::TOPBAR_HEIGHT - 1.0)
    .bg(c(spec::TOPBAR_BG));
    column([
        bar.into(),
        container(spacer())
            .bg(c(spec::RULE))
            .height(1.0)
            .fill_width()
            .into(),
    ])
    .into()
}

/// Turns live on or off; while on, a thread ticks every `LIVE_INTERVAL_MS`.
fn set_live(live: &Store<Live>, on: bool) {
    live.update(|m| {
        m.on = on;
        m.tick = 0;
    });
    if on {
        let live = live.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(spec::LIVE_INTERVAL_MS));
                if !live.lock().on {
                    break;
                }
                live.update(|m| m.tick += 1);
            }
        });
    }
}

fn card(child: dfui::widgets::Container) -> dfui::widgets::Container {
    child
        .bg(c(spec::CARD_BG))
        .radius(spec::CARD_RADIUS)
        .shadow(card_shadow())
}

/// The export button and its menu, with the open flag as their own state.
fn export(open: bool, h: Handle<bool>) -> Element {
    let menu_items = spec::MENU_ITEMS.iter().map(|item| {
        button(label(*item, spec::FONT_SIZE, spec::TEXT))
            .list_item()
            .radius(6.0)
            .padding_xy(12.0, 0.0)
            .height(spec::MENU_ITEM_HEIGHT)
            .on_click(h.with(|open| *open = false))
            .into()
    });
    let menu = popup(
        column(menu_items)
            .bg(c(spec::CARD_BG))
            .radius(8.0)
            .border(1.0, c(spec::RULE))
            .shadow(card_shadow())
            .padding(spec::MENU_PADDING)
            .width(spec::MENU_WIDTH),
    )
    .open(open);
    column([
        button(bold(
            spec::EXPORT_LABEL,
            spec::FONT_SIZE,
            spec::PRIMARY_TEXT,
        ))
        .padding_xy(0.0, 0.0)
        .width(spec::EXPORT_WIDTH)
        .height(spec::CONTROL_HEIGHT)
        .on_click(h.with(|open| *open = !*open))
        .into(),
        menu.into(),
    ])
    .align(AlignItems::FLEX_START)
    .into()
}

fn overview(query: &Store<Query>, live: &Store<Live>, chart: &Store<Chart>) -> Element {
    let kpis = spec::KPIS.iter().enumerate().map(|(k, kpi)| {
        let value = live.view(move |m| bold(spec::kpi_value(k, m.tick), 24.0, spec::TEXT));
        let colors = if kpi.up {
            (spec::UP_BG, spec::UP_TEXT)
        } else {
            (spec::DOWN_BG, spec::DOWN_TEXT)
        };
        let spark = row(kpi.spark.iter().map(|&bar| {
            container(spacer())
                .bg(c(spec::SPARK))
                .radius(2.0)
                .width(spec::SPARK_BAR_WIDTH)
                .height(bar)
                .into()
        }))
        .gap(spec::SPARK_STEP - spec::SPARK_BAR_WIDTH)
        .align(AlignItems::FLEX_END);
        card(row([
            column([
                label(kpi.label, 13.0, spec::MUTED).into(),
                value.into(),
                vgap(6.0),
                row([pill(kpi.delta, colors, 22.0, 8.0)]).into(),
            ])
            .gap(4.0)
            .grow(1.0)
            .into(),
            spark.into(),
        ]))
        .align(AlignItems::FLEX_END)
        .padding_xy(spec::CARD_PADDING, 0.0)
        .padding_top(18.0)
        .padding_bottom(spec::KPI_HEIGHT - 92.0)
        .height(spec::KPI_HEIGHT)
        .grow(1.0)
        .min_width(0.0)
        .into()
    });
    let ch = chart.clone();
    let plot = chart
        .view(move |m| {
            card(column([
                row([
                    bold(spec::CHART_TITLE, spec::TITLE_FONT, spec::TEXT).into(),
                    spacer().grow(1.0).into(),
                    segmented(spec::SEGMENTS, m.segment)
                        .on_change(ch.set(|m, i| m.segment = i))
                        .width(spec::SEGMENT_WIDTH * 3.0 + 4.0)
                        .height(spec::SEGMENT_HEIGHT + 4.0)
                        .into(),
                ])
                .align(AlignItems::CENTER)
                .height(32.0)
                .into(),
                Element::new(Plot {
                    segment: m.segment,
                    compare: m.compare,
                }),
            ]))
            .gap(spec::PLOT_TOP - 264.0)
            .padding(spec::CARD_PADDING)
            .padding_top(16.0)
            .fill()
        })
        .grow(1.0)
        .min_width(0.0);
    let q = query.clone();
    let checks = query.view(move |m| {
        column(Status::ALL.iter().enumerate().map(|(k, status)| {
            row([
                checkbox(m.shown[k])
                    .on_change(q.set(move |m, on| m.shown[k] = on))
                    .width(spec::CHECK_SIZE)
                    .height(spec::CHECK_SIZE)
                    .into(),
                label(status.label(), spec::FONT_SIZE, spec::TEXT).into(),
            ])
            .gap(spec::CHECK_X + 28.0 - spec::CHECK_X - spec::CHECK_SIZE)
            .align(AlignItems::CENTER)
            .height(spec::CHECK_STRIDE)
            .into()
        }))
    });
    let filters = card(column([
        bold(spec::FILTERS_TITLE, spec::TITLE_FONT, spec::TEXT)
            .height(spec::CHECK_TOP - 216.0 - spec::CARD_PADDING)
            .into(),
        checks.into(),
        vgap(spec::COMPARE_Y - spec::CHECK_TOP - 4.0 * spec::CHECK_STRIDE),
        row([
            label(spec::COMPARE_LABEL, spec::FONT_SIZE, spec::TEXT).into(),
            spacer().grow(1.0).into(),
            chart
                .view({
                    let ch = chart.clone();
                    move |m| {
                        toggle(m.compare)
                            .on_change(ch.set(|m, on| m.compare = on))
                            .width(spec::SWITCH_WIDTH)
                            .height(spec::SWITCH_HEIGHT)
                    }
                })
                .into(),
        ])
        .align(AlignItems::CENTER)
        .height(28.0)
        .into(),
        spacer().grow(1.0).into(),
        row([
            button(label(spec::RESET_LABEL, spec::FONT_SIZE, spec::TEXT))
                .color(c(spec::SECONDARY_BG))
                .flat()
                .padding_xy(0.0, 0.0)
                .width(spec::BUTTON_WIDTH)
                .height(spec::CONTROL_HEIGHT)
                .on_click({
                    let (chart, query) = (chart.clone(), query.clone());
                    move |_| {
                        chart.update(|m| *m = Chart::default());
                        query.update(|m| {
                            m.shown = [true; 4];
                            m.search.clear();
                            m.sort(false);
                        });
                    }
                })
                .into(),
            button(bold(spec::APPLY_LABEL, spec::FONT_SIZE, spec::PRIMARY_TEXT))
                .padding_xy(0.0, 0.0)
                .width(spec::BUTTON_WIDTH)
                .height(spec::CONTROL_HEIGHT)
                .on_click(|_| {})
                .into(),
        ])
        .gap(spec::APPLY_X - spec::RESET_X - spec::BUTTON_WIDTH)
        .justify(JustifyContent::FLEX_END)
        .into(),
    ]))
    .padding(spec::CARD_PADDING)
    .width(spec::FILTERS_WIDTH)
    .shrink(0.0);
    let q = query.clone();
    let orders = query
        .view(move |m| {
            let rows = m
                .orders
                .iter()
                .filter(|o| spec::visible(o, &m.shown, &m.search))
                .map(|o| order_row(o).key(o.number as u64));
            let sort = q.with(|m| m.sort(!m.sorted));
            card(column([header(m.sorted, sort, 0.0)]).child(column(rows))).fill_width()
        })
        .fill_width();
    column([
        row(kpis).gap(spec::GAP).into(),
        row([plot.into(), filters.into()])
            .gap(spec::GAP)
            .height(spec::ROW2_HEIGHT)
            .into(),
        orders.into(),
    ])
    .gap(spec::GAP)
    .into()
}

/// The header of the orders; the amount title sorts. `right` is the space after the amount
/// column.
pub fn header(sorted: bool, sort: impl Fn(&mut dfui::EventCx) + 'static, right: f32) -> Element {
    let title = |i: usize| bold(spec::COLUMNS[i], 12.0, spec::MUTED);
    let amount = button(
        row([bold(
            spec::COLUMNS[spec::SORT_COLUMN],
            12.0,
            if sorted { spec::PRIMARY } else { spec::MUTED },
        )
        .into()])
        .justify(JustifyContent::FLEX_END),
    )
    .list_item()
    .color(c(spec::TABLE_HEADER_BG))
    .padding_xy(0.0, 0.0)
    .width(spec::SORT_WIDTH)
    .height(spec::TABLE_HEADER_HEIGHT - 1.0)
    .on_click(sort);
    column([
        cells(
            [
                title(0).into(),
                title(1).into(),
                title(2).into(),
                title(3).into(),
                amount.into(),
            ],
            right,
        )
        .height(spec::TABLE_HEADER_HEIGHT - 1.0)
        .into(),
        rule(spec::RULE),
    ])
    .bg(c(spec::TABLE_HEADER_BG))
    .radius(if right == 0.0 { spec::CARD_RADIUS } else { 0.0 })
    .into()
}

fn rule(color: u32) -> Element {
    container(spacer())
        .bg(c(color))
        .height(1.0)
        .fill_width()
        .into()
}

/// The five cells of a row at the columns of the spec; the last one ends `right` before the
/// row's end, or at `COL_AMOUNT_END` when 0.
fn cells(c: [Element; 5], right: f32) -> dfui::widgets::Container {
    let [order, customer, status, progress, amount] = c;
    let fixed = |e: Element, w: f32| row([e]).width(w).shrink(0.0).into();
    let mut r = row([
        fixed(order, spec::COL_CUSTOMER - spec::COL_ORDER),
        fixed(customer, spec::COL_STATUS - spec::COL_CUSTOMER),
        fixed(status, spec::COL_PROGRESS - spec::COL_STATUS),
        row([progress]).grow(1.0).into(),
        row([amount])
            .justify(JustifyContent::FLEX_END)
            .width(spec::SORT_WIDTH)
            .shrink(0.0)
            .into(),
    ])
    .align(AlignItems::CENTER)
    .padding_left(spec::COL_ORDER);
    if right > 0.0 {
        r = r.padding_right(right);
    } else {
        r = r.width(spec::COL_AMOUNT_END);
    }
    r
}

/// One order row, hovered and pressed like any list item.
pub fn order_row_in(o: &Order, right: f32) -> Element {
    let customer = row([
        avatar(&o.initials, spec::AVATAR, 11.0, o.avatar),
        label(o.customer.clone(), spec::FONT_SIZE, spec::TEXT).into(),
    ])
    .gap(spec::MESSAGE_TEXT_X - spec::MESSAGE_PADDING.1 - spec::MESSAGE_AVATAR);
    let bar = progress(o.progress as f32 / 100.0)
        .accent(c(spec::PRIMARY))
        .track(c(spec::TRACK))
        .width(spec::PROGRESS_WIDTH)
        .height(spec::PROGRESS_HEIGHT);
    let content = column([
        cells(
            [
                label(o.number_text(), spec::FONT_SIZE, spec::MUTED).into(),
                customer.into(),
                pill(o.status.label(), o.status.colors(), 22.0, 10.0),
                bar.into(),
                bold(o.amount(), spec::FONT_SIZE, spec::TEXT).into(),
            ],
            right,
        )
        .height(spec::ORDER_ROW_HEIGHT - 1.0)
        .into(),
        rule(spec::ROW_RULE),
    ]);
    button(content)
        .list_item()
        .radius(0.0)
        .padding_xy(0.0, 0.0)
        .height(spec::ORDER_ROW_HEIGHT)
        .on_click(|_| {})
        .into()
}

fn order_row(o: &Order) -> Element {
    order_row_in(o, 0.0)
}

fn messages_page(messages: &[spec::Message]) -> Element {
    let (down, across) = spec::MESSAGE_PADDING;
    column(messages.iter().map(|m| {
        card(row([
            avatar(&m.initials, spec::MESSAGE_AVATAR, 13.0, m.avatar),
            column([
                row([
                    bold(m.author.clone(), spec::FONT_SIZE, spec::TEXT).into(),
                    label(m.time.clone(), 13.0, spec::MUTED).into(),
                ])
                .gap(8.0)
                .align(AlignItems::CENTER)
                .height(spec::MESSAGE_LINE)
                .into(),
                text(m.body.clone())
                    .size(spec::FONT_SIZE)
                    .color(c(spec::TEXT))
                    .into(),
            ])
            .grow(1.0)
            .min_width(0.0)
            .into(),
        ]))
        .gap(spec::MESSAGE_TEXT_X - across - spec::MESSAGE_AVATAR)
        .padding_xy(across, down)
        .into()
    }))
    .gap(spec::MESSAGE_GAP)
    .into()
}

/// The revenue plot: grid lines behind the bars of the selected series, and with compare on the
/// previous period beside them. Painted directly, as a chart is.
struct Plot {
    segment: usize,
    compare: bool,
}

impl Widget for Plot {
    fn style(&self) -> Style {
        Style {
            size: dfui::taffy::Size {
                width: dfui::taffy::Dimension::percent(1.0),
                height: dfui::taffy::Dimension::length(spec::PLOT_BOTTOM - spec::PLOT_TOP),
            },
            flex_shrink: 0.0,
            ..Style::default()
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        let r = cx.rect;
        let bottom = r.y + r.h;
        for y in spec::GRID_LINES {
            let line = Rect {
                x: r.x,
                y: r.y + y - spec::PLOT_TOP,
                w: r.w,
                h: 1.0,
            };
            cx.fill(line, 0.0, c(spec::GRID));
        }
        let bar = |cx: &mut PaintCx, x: f32, w: f32, h: f32, color: Color| {
            let b = Rect {
                x,
                y: bottom - h,
                w,
                h,
            };
            cx.fill(b, 4.0_f32.min(w / 2.0), color);
        };
        for i in 0..spec::CHART_BARS {
            let slot = r.x + i as f32 * spec::CHART_SLOT;
            let h = spec::bar_height(self.segment, i);
            if self.compare {
                let p = spec::previous_height(self.segment, i);
                bar(cx, slot + 3.0, 8.0, p, c(spec::BAR_PREVIOUS));
                bar(cx, slot + 13.0, 8.0, h, c(spec::BAR));
            } else {
                bar(cx, slot + 4.0, 17.0, h, c(spec::BAR));
            }
        }
    }
}
