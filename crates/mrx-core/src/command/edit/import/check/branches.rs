//! Which node is in which folder. The list can be one long chain, so nobody walks up in it.

use super::super::Row;

/// Every branch takes a run of places, and the branches inside it take parts of that run.
pub(super) struct Branches {
    /// Of each node: its own place, and the first one after its branch.
    runs: Vec<(usize, usize)>,
}

impl Branches {
    pub(super) fn of(rows: &[Row]) -> Self {
        // What is in a folder comes after it: from the end every size is known in time.
        let mut sizes = vec![1; rows.len()];
        for (number, row) in rows.iter().enumerate().rev() {
            if let Some(parent) = row.parent {
                sizes[parent] += sizes[number];
            }
        }
        let mut runs = Vec::with_capacity(rows.len());
        // The next free place in the branch of each node, and at the top.
        let (mut free, mut top) = (Vec::with_capacity(rows.len()), 0);
        for (row, size) in rows.iter().zip(sizes) {
            let next = match row.parent {
                Some(parent) => &mut free[parent],
                None => &mut top,
            };
            let start = *next;
            *next += size;
            runs.push((start, start + size));
            free.push(start + 1);
        }
        Self { runs }
    }

    /// Is the node somewhere in the folder?
    pub(super) fn contains(&self, folder: usize, node: usize) -> bool {
        let (start, end) = self.runs[folder];
        let (place, _) = self.runs[node];
        start < place && place < end
    }
}
