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
        let (preview, paths) = match expected.split_once('/') {
            None => (
                format!("rename ./{input} to ./{expected}"),
                vec![expected.to_string()],
            ),
            Some((folder, basename)) => {
                let preview = if basename == *input {
                    format!("move ./{input} to ./{folder}")
                } else {
                    format!("move and rename ./{input} to ./{expected}")
                };
                (preview, vec![format!("{folder}/"), expected.to_string()])
            }
        };
        ocd(&dir)
            .args(["mrn", "--noui", "--dry-run", rules])
            .assert()
            .success()
            .stdout(format!("{preview}\n"))
            .stderr("");
        assert_eq!(listing(&dir), [*input], "{row}");
        ocd(&dir)
            .args(["mrn", "--noui", "--yes", rules])
            .assert()
            .success();
        assert_eq!(listing(&dir), paths, "{row}");
    }
}
