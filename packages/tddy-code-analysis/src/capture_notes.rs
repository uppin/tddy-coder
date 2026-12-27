//! What a capture has to say that its coverage does not show: the tests it did not run, the ones it ran
//! outside their build system's sandbox, and the ones that failed. Kept beside the artifacts, so that a report
//! made later says it too: without it, code that no test reached on this host reads as untested.

use std::path::Path;

use crate::Result;

const FILE: &str = "capture-notes.json";

pub(crate) fn write_capture_notes(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
    notes: &[String],
) -> Result<()> {
    fs.write(
        &coverage_dir.join(FILE),
        serde_json::to_string_pretty(notes)?.as_bytes(),
    )?;
    Ok(())
}

/// The notes of the capture in `coverage_dir`; none for a directory that holds no note file.
///
/// `fs` is the filesystem port it goes through.
pub fn load_capture_notes_on(
    fs: &dyn tddy_fs_contract::Fs,
    coverage_dir: &Path,
) -> Result<Vec<String>> {
    let path = coverage_dir.join(FILE);
    if !fs.exists(&path) {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&fs.read_to_string(&path)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn the_notes_of_a_capture_are_read_back_as_written() {
        // Given
        let fs = tddy_fs_testing::mem_fs();
        fs.create_dir_all(Path::new("/coverage"))
            .expect("the directory");
        let notes = vec!["not run: tests/slow.rs".to_string()];

        // When
        write_capture_notes(fs.as_ref(), Path::new("/coverage"), &notes).expect("written");

        // Then
        assert_eq!(
            load_capture_notes_on(fs.as_ref(), Path::new("/coverage")).expect("read"),
            notes
        );
    }
}
