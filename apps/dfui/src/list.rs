//! The list scenario: the header of the orders over dfui's virtualized `list`, whose model makes
//! each order only when its row is built.

use std::rc::Rc;

use dfui::Element;
use dfui::model::ListModel;
use dfui::widgets::{Styled, column, list, stateful_with};

use crate::dashboard::{header, order_row_in};
use crate::spec::{self, Order};

/// The amount column ends this far from the right edge.
const RIGHT: f32 = 24.0;

struct Rows {
    order: Rc<Vec<u32>>,
    sorted: bool,
}

impl ListModel for Rows {
    type Item = Order;
    fn len(&self) -> usize {
        self.order.len()
    }
    fn with<R>(&self, i: usize, f: impl FnOnce(&Order) -> R) -> R {
        f(&spec::order(self.order[i] as usize))
    }
    // A sort makes a new list rather than moving rows, so the list stays at the top.
    fn key(&self, i: usize) -> u64 {
        u64::from(self.order[i]) | (u64::from(self.sorted) << 32)
    }
}

struct State {
    count: usize,
    sorted: bool,
    order: Rc<Vec<u32>>,
}

pub fn view(count: usize) -> Element {
    stateful_with(
        move || State {
            count,
            sorted: false,
            order: Rc::new(spec::list_order(count, false)),
        },
        |s: &State, h| {
            let rows = Rows {
                order: s.order.clone(),
                sorted: s.sorted,
            };
            let sort = h.with(|s| {
                s.sorted = !s.sorted;
                s.order = Rc::new(spec::list_order(s.count, s.sorted));
            });
            column([
                header(s.sorted, sort, RIGHT),
                list(rows, |o: &Order| order_row_in(o, RIGHT)).fill().into(),
            ])
            .fill()
        },
    )
    .fill()
    .into()
}
