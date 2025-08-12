#[derive(Debug, PartialEq)]
pub enum DiffOp {
    Insert {
        pos: usize,
        text: String,
    },
    Delete {
        pos: usize,
        len: usize,
    },
    Replace {
        pos: usize,
        old: String,
        new: String,
    },
}

pub fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(':', "\\:")
        .replace('-', "\\-")
}

pub fn unescape(text: &str) -> String {
    let mut result = String::new();
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                match next {
                    'n' => result.push('\n'),
                    ':' => result.push(':'),
                    '-' => result.push('-'),
                    '\\' => result.push('\\'),
                    _ => {
                        result.push('\\');
                        result.push(next);
                    }
                }
            }
        } else {
            result.push(c);
        }
    }

    result
}

pub fn lcs_diff(old: &str, new: &str) -> Vec<DiffOp> {
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let lcs_length = lcs_length(&old_chars, &new_chars);

    let mut i = old_chars.len();
    let mut j = new_chars.len();
    let mut ops = vec![];
    let mut tmp_old = vec![];
    let mut tmp_new = vec![];

    while i > 0 || j > 0 {
        if i > 0 && j > 0 && old_chars[i - 1] == new_chars[j - 1] {
            if !tmp_old.is_empty() || !tmp_new.is_empty() {
                let start = i;
                if tmp_old.is_empty() {
                    ops.push(DiffOp::Insert {
                        pos: start,
                        text: tmp_new.iter().rev().collect(),
                    });
                } else if tmp_new.is_empty() {
                    ops.push(DiffOp::Delete {
                        pos: start,
                        len: tmp_old.len(),
                    });
                } else {
                    ops.push(DiffOp::Replace {
                        pos: start,
                        old: tmp_old.iter().rev().collect(),
                        new: tmp_new.iter().rev().collect(),
                    });
                }
                tmp_old.clear();
                tmp_new.clear();
            }
            i -= 1;
            j -= 1;
        } else if j > 0 && (i == 0 || lcs_length[i][j - 1] >= lcs_length[i - 1][j]) {
            tmp_new.push(new_chars[j - 1]);
            j -= 1;
        } else if i > 0 {
            tmp_old.push(old_chars[i - 1]);
            i -= 1;
        }
    }

    // Resto final si arranca con diferencia
    if !tmp_old.is_empty() || !tmp_new.is_empty() {
        let start = 0;
        if tmp_old.is_empty() {
            ops.push(DiffOp::Insert {
                pos: start,
                text: tmp_new.iter().rev().collect(),
            });
        } else if tmp_new.is_empty() {
            ops.push(DiffOp::Delete {
                pos: start,
                len: tmp_old.len(),
            });
        } else {
            ops.push(DiffOp::Replace {
                pos: start,
                old: tmp_old.iter().rev().collect(),
                new: tmp_new.iter().rev().collect(),
            });
        }
    }

    ops.reverse();
    ops
}

fn lcs_length(old_text: &[char], new_text: &[char]) -> Vec<Vec<i32>> {
    let m = old_text.len();
    let n = new_text.len();

    let mut lcs_length = vec![vec![0; n + 1]; m + 1];
    for (i, _) in old_text.iter().enumerate().take(m) {
        for (j, _) in new_text.iter().enumerate().take(n) {
            if old_text[i] == new_text[j] {
                lcs_length[i + 1][j + 1] = lcs_length[i][j] + 1;
            } else {
                lcs_length[i + 1][j + 1] = lcs_length[i + 1][j].max(lcs_length[i][j + 1]);
            }
        }
    }

    lcs_length
}

pub fn apply_diff_ops_lcs(base: &str, ops: &[DiffOp]) -> String {
    let mut chars: Vec<char> = base.chars().collect();

    // Aplicamos de atrás hacia adelante para preservar las posiciones originales
    for op in ops.iter().rev() {
        match op {
            DiffOp::Insert { pos, text } => {
                let insert_chars: Vec<char> = text.chars().collect();
                if *pos <= chars.len() {
                    chars.splice(*pos..*pos, insert_chars);
                }
            }
            DiffOp::Delete { pos, len } => {
                if *pos + *len <= chars.len() {
                    chars.drain(*pos..(*pos + *len));
                }
            }
            DiffOp::Replace { pos, old, new } => {
                let old_len = old.chars().count();
                let new_chars: Vec<char> = new.chars().collect();

                // Me aseguro de que el texto a reemplazar coincide con mi texto actual
                let actual_old: String = chars
                    .get(*pos..(*pos + old_len))
                    .unwrap_or(&[])
                    .iter()
                    .collect();

                if actual_old == *old {
                    chars.splice(*pos..(*pos + old_len), new_chars);
                } else {
                    // TO DO: no coincide el texto a reemplazar
                }
            }
        }
    }

    chars.into_iter().collect()
}

pub fn parse_vec_diff_ops_to_string(ops: &[DiffOp]) -> String {
    let mut string = String::new();
    for op in ops {
        match op {
            DiffOp::Delete { pos, len } => {
                string.push_str("DELETE:");
                string.push_str(&pos.to_string());
                string.push(':');
                string.push_str(&len.to_string());
            }
            DiffOp::Insert { pos, text } => {
                string.push_str("INSERT:");
                string.push_str(&pos.to_string());
                string.push(':');
                string.push_str(&escape(text));
            }
            DiffOp::Replace { pos, old, new } => {
                string.push_str("REPLACE:");
                string.push_str(&pos.to_string());
                string.push(':');
                string.push_str(&escape(old));
                string.push(':');
                string.push_str(&escape(new));
            }
        }
        string.push('-');
    }
    string
}

pub fn parse_string_to_vec_diff_ops(input: &str) -> Vec<DiffOp> {
    let mut ops = Vec::new();

    for part in input.split('-') {
        if part.is_empty() {
            continue;
        }

        let mut segments = vec![];
        let mut current = String::new();
        let mut chars = part.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' {
                current.push(c);
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else if c == ':' {
                segments.push(current.clone());
                current.clear();
            } else {
                current.push(c);
            }
        }
        segments.push(current);

        match segments.as_slice() {
            [a, b, c] if a == "DELETE" => {
                if let (Ok(pos), Ok(len)) = (b.parse::<usize>(), c.parse::<usize>()) {
                    ops.push(DiffOp::Delete { pos, len });
                }
            }
            [a, b, c] if a == "INSERT" => {
                if let Ok(pos) = b.parse::<usize>() {
                    ops.push(DiffOp::Insert {
                        pos,
                        text: unescape(c),
                    });
                }
            }
            [a, b, c, d] if a == "REPLACE" => {
                if let Ok(pos) = b.parse::<usize>() {
                    ops.push(DiffOp::Replace {
                        pos,
                        old: unescape(c),
                        new: unescape(d),
                    });
                }
            }
            _ => {
                eprintln!("Entrada inválida: {part}");
            }
        }
    }

    ops
}

#[cfg(test)]
mod test {
    use crate::diff::*;

    #[test]
    fn test01_diff_between_two_equals_slices_return_empty_vec() {
        let old = "This text is a text that is going to be equals to the other text in this test";
        let new = "This text is a text that is going to be equals to the other text in this test";

        let diff_vec = lcs_diff(old, new);

        assert!(diff_vec.is_empty());
    }

    #[test]
    fn test02_diff_returns_correctly_diff_vec_with_size_4() {
        let old = "This text is a text that is going to be equals to the other text in this test";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new =
            "This text is not a text that is going to be equals to the other text in this test";

        let diff_vec = lcs_diff(old, new);

        assert_eq!(
            diff_vec,
            vec![DiffOp::Insert {
                pos: 12,
                text: " not".to_string()
            }]
        );
    }

    #[test]
    fn test03_diff_correctly_makes_replace_operation() {
        let old = "This text is a text that is going to be equals to the other text in this test";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new =
            "This text is a replace that is going to be equals to the other text in this test";

        let diff_vec = lcs_diff(old, new);

        let old = apply_diff_ops_lcs(old, &diff_vec);
        assert_eq!(old, new);
    }

    #[test]
    fn test04_diff_correctly_makes_delete_operation() {
        let old = "This text is a text that is going to be equals to the other text in this test";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new = "This text is going to be equals to the other text in this test";

        let diff_vec = lcs_diff(old, new);

        let old = apply_diff_ops_lcs(old, &diff_vec);
        assert_eq!(old, new);
    }

    #[test]
    fn test05_diff_correctly_makes_insert_operation() {
        let old = "This text is going to be equals to the other text in this test";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new = "This text is going to be (SURPRISE TEXT) equals to (HERE TOO) the other text in this test";

        let diff_vec = lcs_diff(old, new);

        let old = apply_diff_ops_lcs(old, &diff_vec);
        assert_eq!(diff_vec.len(), 2);
        assert_eq!(old, new);
    }

    #[test]
    fn test06_diff_correctly_makes_multiple_operation() {
        let old = "This text is going to be the longest test in this test-suit, because in this one we have to do
        insert, replace and delete operations";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new = "This text is in this test-suit, cause in this one it have to perform another operations";
        let diff_vec = lcs_diff(old, new);

        let old = apply_diff_ops_lcs(old, &diff_vec);
        assert_eq!(old, new);
    }

    #[test]
    fn test07_diff_correctly_deletes_in_both_sides() {
        let old = "This text is going to be the longest test in this test-suit, because in this one we have to do
        insert, replace and delete operations";
        //notice that we added "not " in the new text so the vec diff must have 4 DiffOp Insertions
        let new = "longest test in this test-suit, because in this one we have to do
        insert, replace";
        let diff_vec = lcs_diff(old, new);

        let old = apply_diff_ops_lcs(old, &diff_vec);
        assert_eq!(old, new);
    }
}
