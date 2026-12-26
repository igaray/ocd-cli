//! Compare ASCII digit runs without converting them to bounded integers.
use std::cmp::Ordering;

fn digits(text: &str) -> (&str, &str) {
    let count = text.bytes().take_while(u8::is_ascii_digit).count();
    text.split_at(count)
}

pub(super) fn compare(mut left: &str, mut right: &str) -> Ordering {
    while let (Some(a), Some(b)) = (left.chars().next(), right.chars().next()) {
        if a.is_ascii_digit() && b.is_ascii_digit() {
            let (x, rest_x) = digits(left);
            let (y, rest_y) = digits(right);
            let significant_x = x.trim_start_matches('0');
            let significant_y = y.trim_start_matches('0');
            let order = significant_x
                .len()
                .cmp(&significant_y.len())
                .then_with(|| significant_x.cmp(significant_y))
                .then_with(|| x.len().cmp(&y.len()));
            if order != Ordering::Equal {
                return order;
            }
            left = rest_x;
            right = rest_y;
        } else {
            if a != b {
                return a.cmp(&b);
            }
            left = left.split_at(a.len_utf8()).1;
            right = right.split_at(b.len_utf8()).1;
        }
    }
    left.len().cmp(&right.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_runs_preserve_zero_padding_and_do_not_overflow() {
        let names = [
            "é0",
            "é00",
            "é1",
            "é01",
            "é001",
            "é2a2",
            "é2a10",
            "é10",
            "é9999999999999999999999999",
            "é10000000000000000000000000",
        ];
        for (i, a) in names.iter().enumerate() {
            for (j, b) in names.iter().enumerate() {
                assert_eq!(compare(a, b), i.cmp(&j), "{a} vs {b}");
            }
        }
    }
}
