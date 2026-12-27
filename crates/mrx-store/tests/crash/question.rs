//! A damaged file with a newer, whole `.new` next to it, and changes at a bad moment.

use super::*;
use mrx_store::{DataFile, Erased, Problem, Recovery};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The previous copy is the first document and the `.new` the third.
fn damaged(steps: &Steps) -> FailingDisk {
    let mut files = saved(&[&steps.documents[0], &steps.documents[1]]).files();
    let newest = saved(&[&steps.documents[2]]).files()["connections.json"].clone();
    files.insert("connections.json".to_owned(), b"{ damaged".to_vec());
    files.insert("connections.json.new".to_owned(), newest);
    FailingDisk::new(files)
}

/// The answer was "without this file" or "the previous copy", never "the unfinished one".
#[test]
fn an_unfinished_file_that_stays_is_not_the_answer() {
    let steps = steps();
    let before = damaged(&steps);
    for answer in [Recovery::set_aside, Recovery::use_previous_copy] {
        let open = |disk: &Shared| recovery(start(disk));
        let (first, end) = operations(&before, open, |recovery| {
            answer(recovery).map(drop).unwrap();
        });
        let mut untouched = 0;
        for failed in first..end {
            let disk = share(before.clone().fail([failed]));
            let result = answer(open(&disk));
            let after = look(&disk).files();
            if after.contains_key("connections.json.new")
                && after["connections.json.new"] == before.files()["connections.json.new"]
            {
                assert!(result.is_err(), "failed {failed}");
                assert!(after == before.files(), "failed {failed}");
                untouched += 1;
            }
            if let Opened::Ready(_, read, _) = start(&share(FailingDisk::new(after))) {
                assert!(read.tree != steps.documents[2].tree, "failed {failed}");
            }
        }
        assert_eq!(untouched, 1);
    }
}

/// Another program replaces a file just before one of the reads.
pub struct Repaired {
    pub disk: Shared,
    pub name: &'static str,
    pub reads: Arc<AtomicUsize>,
    pub before: usize,
    pub content: Vec<u8>,
    /// Whether there was nothing to replace any more.
    pub late: Arc<AtomicBool>,
}

impl Disk for Repaired {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        if self.reads.fetch_add(1, Ordering::Relaxed) == self.before {
            let is_gone = matches!(self.disk.read(self.name), Ok(None));
            self.late.store(is_gone, Ordering::Relaxed);
            replace_outside(&self.disk, self.name, &self.content);
        }
        self.disk.read(name)
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        self.disk.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.disk.write_new(name, bytes)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.disk.rename(from, to)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        self.disk.erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.disk.sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.disk.list()
    }
}

/// Also while the program is still looking for the problem.
#[test]
fn a_repair_during_the_start_is_not_undone() {
    let steps = steps();
    let mut files = saved(&[&steps.documents[0], &steps.documents[1]]).files();
    let content = files["connections.json"].clone();
    files.insert("connections.json".to_owned(), b"{ damaged".to_vec());
    let mut questions = 0;
    for before in 0.. {
        let disk = share(FailingDisk::new(files.clone()));
        let reads = Arc::new(AtomicUsize::new(0));
        let own = Repaired {
            disk: disk.clone(),
            name: "connections.json",
            reads: reads.clone(),
            before,
            content: content.clone(),
            late: Arc::default(),
        };
        let opened = open_on(Box::new(own), home()).unwrap();
        if reads.load(Ordering::Relaxed) <= before {
            break;
        }
        let opened = match opened {
            Opened::Problem(question) => {
                let file = DataFile::Connections;
                let previous_copy = true;
                assert_eq!(
                    question.problem(),
                    &Problem::Damaged {
                        file,
                        previous_copy
                    }
                );
                questions += 1;
                question.use_previous_copy().unwrap()
            }
            opened => opened,
        };
        let context = format!("before read {before}");
        assert_eq!(steps.which(&ready(opened).1, &context).0, 1, "{context}");
        assert!(
            look(&disk).files()["connections.json"] == content,
            "{context}"
        );
    }
    assert!(questions > 0);
}
