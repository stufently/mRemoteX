//! Links under the pointer.

mod address;
mod apart;
mod bare;
mod joined;
mod long;
mod marked;
mod osc8;
mod parts;
mod unsure;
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

/// Checks the link of the first row, and that each cell of it gives the same one.
fn check(name: &str, cols: u16, rows: &[&str], path: &str, doubt: Option<Doubt>) {
    let t = term(cols, rows.len() as u16 + 1, &rows.join("\r\n"));
    let first = rows[0]
        .trim_start_matches("\x1b[4m")
        .trim_start_matches("\x1b[34m");
    let column = first.chars().collect::<Vec<_>>();
    let column = column
        .windows(4)
        .position(|part| part == ['h', 't', 't', 'p']);
    let found = t.link_at(0, column.unwrap() as u16).unwrap();
    assert_eq!(
        found.address.as_str(),
        format!("https://a.example/{path}"),
        "{name}"
    );
    assert_eq!(found.doubt, doubt, "{name}");
    let mut count = 0;
    for &(row, first, last) in &found.cells {
        for col in first..=last {
            assert!(
                t.link_at(row, col).is_some_and(|link| link == found),
                "{name} {row} {col}"
            );
            count += 1;
        }
    }
    // Nothing else is underlined: no border, no space before a row.
    assert_eq!(count, found.address.as_str().len(), "{name}");
}
