//! The text of a PDF as rows, read by a library that is not made for hostile files.

use std::collections::BTreeMap;
use std::sync::Once;
use std::time::Duration;

use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform, output_doc};
use tokio::sync::{Semaphore, oneshot};

/// Much more than any payslip.
const MAX_CHARACTERS: usize = 200_000;
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// The name of the thread that reads a file.
const THREAD: &str = "payslip";
/// Files read at the same time. A thread cannot be stopped, so one that takes too long keeps its
/// place until it ends.
static PLACES: Semaphore = Semaphore::const_new(2);

const DAMAGED: &str = "This PDF cannot be read. It may be damaged or protected with a password.";

/// The rows of all pages from top to bottom. Spaces are kept, so that columns can be counted.
pub async fn rows(file: Vec<u8>) -> Result<Vec<String>, &'static str> {
    // The start may have a few other bytes before it.
    if !file.windows(5).take(1024).any(|start| start == b"%PDF-") {
        return Err("This file is not a PDF.");
    }
    let rows = guarded(TIME_LIMIT, move || read(&file)).await?;
    let rows = rows.map_err(|_| DAMAGED)?;
    if rows.iter().all(|row| row.trim().is_empty()) {
        return Err("This PDF has no text to read. It is probably a scan.");
    }
    Ok(rows)
}

/// Runs work that may fail badly or never end, in a thread of its own.
async fn guarded<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, &'static str> {
    const BUSY: &str = "Other payslips are being read. Try again in a moment.";
    const SLOW: &str = "This PDF takes too long to read.";
    keep_panics_quiet();
    let place = tokio::time::timeout(limit, PLACES.acquire()).await;
    let place = place.map_err(|_| BUSY)?.map_err(|_| BUSY)?;
    let (send, receive) = oneshot::channel();
    std::thread::Builder::new()
        .name(THREAD.into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let _place = place;
            let _ = send.send(work());
        })
        .map_err(|_| BUSY)?;
    match tokio::time::timeout(limit, receive).await {
        Ok(Ok(done)) => Ok(done),
        // The thread ended without an answer, so the library gave up.
        Ok(Err(_)) => Err(DAMAGED),
        Err(_) => Err(SLOW),
    }
}

/// The message of a panic can have a part of the file, which must not get into the log.
fn keep_panics_quiet() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            if std::thread::current().name() != Some(THREAD) {
                usual(panic);
            }
        }));
    });
}

fn read(file: &[u8]) -> Result<Vec<String>, OutputError> {
    let document = Document::load_mem(file)?;
    let mut rows = Rows::default();
    output_doc(&document, &mut rows)?;
    Ok(rows.found.into_values().collect())
}

/// Collects characters by page and height. The library knows no exact widths of some fonts, so
/// positions from left to right are not used: within a row, text is in the order of the file.
#[derive(Default)]
struct Rows {
    page: u32,
    characters: usize,
    found: BTreeMap<(u32, i64), String>,
}

impl OutputDev for Rows {
    fn begin_page(
        &mut self,
        page: u32,
        _: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.page = page;
        Ok(())
    }

    fn output_character(
        &mut self,
        at: &Transform,
        _: f64,
        _: f64,
        _: f64,
        text: &str,
    ) -> Result<(), OutputError> {
        self.characters += 1;
        if self.characters > MAX_CHARACTERS {
            return Err(std::io::Error::other("too much text").into());
        }
        // Heights grow upwards.
        let row = (self.page, -at.m32.round() as i64);
        self.found.entry(row).or_default().push_str(text);
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn work_that_fails_or_never_ends_gives_a_message() {
        let limit = Duration::from_millis(200);
        assert_eq!(guarded(limit, || 5).await, Ok(5));
        let failed = guarded(limit, || -> i32 { panic!("a part of the file") }).await;
        assert_eq!(failed, Err(DAMAGED));
        let slow = guarded(limit, || std::thread::sleep(Duration::from_millis(400))).await;
        assert!(slow.unwrap_err().contains("too long"));
    }
}
