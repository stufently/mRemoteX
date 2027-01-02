//! Links under the pointer.

mod address;
mod apart;
mod bare;
mod joined;
mod long;
mod marked;
mod osc8;
mod parts;
mod written;

use mrx_term::{Doubt, GridSize, Link, Offers, TerminalModel};

const ST: &str = "\x1b\\";

fn term(cols: u16, rows: u16, output: &str) -> TerminalModel {
    let mut term = TerminalModel::new(GridSize::new(cols, rows), 100, Offers::default());
    term.feed(output.as_bytes());
    term
}

fn is_doubtful(link: &Link, expected: Option<Doubt>) -> bool {
    link.doubt == expected
}

/// The address under this cell.
fn address_at(term: &TerminalModel, row: u16, column: u16) -> Option<String> {
    let link = term.link_at(row, column)?;
    Some(link.address.as_str().to_owned())
}

/// This text as a link to the address.
fn marked(address: &str, text: &str) -> String {
    format!("\x1b]8;;{address}{ST}{text}\x1b]8;;{ST}")
}
