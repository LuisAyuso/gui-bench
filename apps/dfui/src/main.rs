//! dfui under gui-bench: one window per run that shows the scenario the command line names.

#[path = "../../shared/cli.rs"]
mod cli;
mod dashboard;
mod list;
#[path = "../../shared/dashboard.rs"]
mod spec;

use dfui::{App, Color, Element, Theme};

use crate::cli::Scenario;

const NAME: &str = "dfui-bench";

struct Bench(Scenario, dashboard::Stores);

impl App for Bench {
    fn view(&self) -> Element {
        match self.0 {
            Scenario::App { count } => dashboard::view(count, &self.1),
            Scenario::List { count } => list::view(count),
        }
    }
    fn title(&self) -> String {
        self.0.title().into()
    }
    fn size(&self) -> Option<(f32, f32)> {
        Some(spec::WINDOW)
    }
    fn decorations(&self) -> bool {
        false
    }
    fn theme(&self) -> Theme {
        Theme {
            background: c(spec::PAGE_BG),
            surface: c(spec::CARD_BG),
            ink: c(spec::TEXT),
            muted: c(spec::MUTED),
            accent: c(spec::PRIMARY),
            on_accent: c(spec::PRIMARY_TEXT),
            track: c(spec::TRACK),
            outline: c(spec::INPUT_BORDER),
            divider: c(spec::RULE),
            ..Theme::default()
        }
    }
    fn background(&self) -> Color {
        c(spec::PAGE_BG)
    }
}

/// The spec's `0xrrggbb` as a color.
pub fn c(rgb: u32) -> Color {
    Color::hex(rgb)
}

fn main() {
    let scenario = cli::from_env(NAME);
    let count = match scenario {
        Scenario::App { count } | Scenario::List { count } => count,
    };
    dfui::run(Bench(scenario, dashboard::Stores::new(count)));
}
