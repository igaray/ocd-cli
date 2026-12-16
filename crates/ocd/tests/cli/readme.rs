//! Execute the documented rules as arguments, never as shell commands.
use crate::common::{listing, ocd, tree};

const README: &str = include_str!("../../../../README.md");

#[test]
fn documented_renames_match_the_preview_and_the_filesystem() {
    let (_, examples) = README.split_once("<!-- mrn-examples -->").unwrap();
    let (table, _) = examples.split_once("<!-- /mrn-examples -->").unwrap();
    let mut rows = table.trim().lines().skip(2).peekable();
    assert!(rows.peek().is_some());
    for row in rows {
        let cells = row
            .trim_matches('|')
            .split('|')
            .map(|cell| cell.trim().trim_matches('`'))
            .collect::<Vec<_>>();
        let [input, rules, expected] = cells.as_slice() else {
            panic!("invalid README row: {row}");
        };
        let dir = tree(&[input]);
        ocd(&dir)
            .args(["mrn", "--dry-run", rules])
            .assert()
            .success()
            .stdout(format!("rename ./{input} to ./{expected}\n"))
            .stderr("");
        assert_eq!(listing(&dir), [*input], "{row}");
        ocd(&dir).args(["mrn", "--yes", rules]).assert().success();
        assert_eq!(listing(&dir), [*expected], "{row}");
    }
}
