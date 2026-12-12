//! Tests for the file name transformations in `transform`.

use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;
use crate::ocd::mrn::transform::*;

macro_rules! test {
    ($t:ident : $s1:expr => $s2:expr) => {
        #[test]
        fn $t() {
            assert_eq!($s1, $s2)
        }
    };
}

test!(lower_case:
    apply_lower_case("LoWeRcAsE") => "lowercase");
test!(upper_case_test:
    apply_upper_case("UpPeRcAsE") => "UPPERCASE");
// test!(title_case_test_1:
//     apply_title_case("A tItLe HaS mUlTiPlE wOrDs") => "A Title Has Multiple Words");
test!(sentence_case_test_1:
    apply_sentence_case("A sEnTeNcE HaS mUlTiPlE wOrDs") => "A sentence has multiple words");
test!(sentence_case_test_2:
    apply_sentence_case("a sentence has multiple words") => "A sentence has multiple words");
test!(sentence_case_test_3:
    apply_sentence_case("A SENTENCE HAS MULTIPLE WORDS") => "A sentence has multiple words");
test!(sentence_case_test_4:
    apply_sentence_case("A sEnTeNcE HaS mUlTiPlE wOrDs") => "A sentence has multiple words");
test!(camel_case_join_test:
    apply_join_camel_case("Camel case Join") => "CamelCaseJoin");
test!(camel_case_split_test_1:
    apply_split_camel_case("CamelCase") => "Camel Case");
test!(camel_case_split_test_2:
    apply_split_camel_case("CamelCaseSplit") => "Camel Case Split");
test!(camel_case_split_test_3:
    apply_split_camel_case("XMLHttpRequest") => "Xml Http Request");
test!(insert_test_1:
    apply_insert("aa bb", " cc", &Position::End) => "aa bb cc");
test!(insert_test_2:
    apply_insert("aa bb", " cc", &Position::Index(2)) => "aa cc bb");
test!(insert_test_3:
    apply_insert("aa bb", "cc ", &Position::Index(0)) => "cc aa bb");
test!(sanitize_test:
    apply_sanitize("04 Three village scenes_ Lakodalom [BB 87_B]") => "04 Three village scenes Lakodalom BB 87 B");
test!(delete_test_1:
    apply_delete("aa bb cc", 0, &Position::End) => "");
test!(delete_test_2:
    apply_delete("aa bb cc", 0, &Position::Index(3)) => "bb cc");
test!(delete_test_3:
    apply_delete("aa bb cc", 0, &Position::Index(42)) => "");
test!(replace_test:
    apply_replace("aa bbccdd ee", &ReplaceArg::Text("cc".to_string()), &ReplaceArg::Text("ff".to_string())) => "aa bbffdd ee");
test!(replace_space_dash_test:
    apply_replace("aa bb cc dd", &ReplaceArg::Space, &ReplaceArg::Dash) => "aa-bb-cc-dd");
test!(replace_space_period_test:
    apply_replace("aa bb cc dd", &ReplaceArg::Space, &ReplaceArg::Period) => "aa.bb.cc.dd");
test!(replace_space_under_test:
    apply_replace("aa bb cc dd", &ReplaceArg::Space, &ReplaceArg::Underscore) => "aa_bb_cc_dd");
test!(replace_dash_period_test:
    apply_replace("aa-bb-cc-dd", &ReplaceArg::Dash, &ReplaceArg::Period) => "aa.bb.cc.dd");
test!(replace_dash_space_test:
    apply_replace("aa-bb-cc-dd", &ReplaceArg::Dash, &ReplaceArg::Space) => "aa bb cc dd");
test!(replace_dash_under_test:
    apply_replace("aa-bb-cc-dd", &ReplaceArg::Dash, &ReplaceArg::Underscore) => "aa_bb_cc_dd");
test!(replace_period_dash_test:
    apply_replace("aa.bb.cc.dd", &ReplaceArg::Period, &ReplaceArg::Dash) => "aa-bb-cc-dd");
test!(replace_period_space_test:
    apply_replace("aa.bb.cc.dd", &ReplaceArg::Period, &ReplaceArg::Space) => "aa bb cc dd");
test!(replace_period_under_test:
    apply_replace("aa.bb.cc.dd", &ReplaceArg::Period, &ReplaceArg::Underscore) => "aa_bb_cc_dd");
test!(replace_under_dash_test:
    apply_replace("aa_bb_cc_dd", &ReplaceArg::Underscore, &ReplaceArg::Dash) => "aa-bb-cc-dd");
test!(replace_under_period_test:
    apply_replace("aa_bb_cc_dd", &ReplaceArg::Underscore, &ReplaceArg::Period) => "aa.bb.cc.dd");
test!(replace_under_space_test:
    apply_replace("aa_bb_cc_dd", &ReplaceArg::Underscore, &ReplaceArg::Space) => "aa bb cc dd");

#[test]
fn reorder_joins_the_selected_fields() {
    let fields = ["a", "b", "c"];
    assert_eq!(reorder_fields(&fields, "3 1 2").unwrap(), "c a b");
    assert_eq!(reorder_fields(&fields, "2").unwrap(), "b");
    assert_eq!(reorder_fields(&fields, "1 1").unwrap(), "a a");
}

#[test]
fn reorder_rejects_indexes_that_are_not_fields() {
    let fields = ["a", "b", "c"];
    for input in ["0", "4", "x", "1  2", ""] {
        let error = reorder_fields(&fields, input).unwrap_err().to_string();
        assert!(error.contains("expected a number from 1 to 3"), "{error}");
    }
}
