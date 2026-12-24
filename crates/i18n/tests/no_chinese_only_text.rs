//! Guard: Chinese (and Japanese) belongs only in localized text, that is, in string literals inside `tr!(…)`.
//!
//! Scans the source of the app, the CLI and the library crates; anywhere else it is an offender,
//! including comments, terminal logs (`eprintln!` / `println!`) and `expect` / `panic!` messages.
//! Exceptions: test code marked `#[cfg(test)]`, and `apps/halokey/src/text.rs`, which writes out
//! all three languages for the language given by its caller.

use std::path::{Path, PathBuf};

const SCANNED: &[&str] = &[
    "apps/halokey/src",
    "crates/cli/src",
    "crates/hid/src",
    "crates/host/src",
    "crates/i18n/src",
    "crates/input/src",
    "crates/proto/src",
    "crates/runtime/src",
    "crates/wm/src",
];

const SKIPPED_FILES: &[&str] = &["apps/halokey/src/text.rs"];

/// Han characters, kana, and CJK or full-width punctuation.
fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// String literals (start and end, counted in characters); comments and the insides of literals are
/// also marked as "not code".
struct Lexed {
    chars: Vec<char>,
    is_code: Vec<bool>,
    strings: Vec<(usize, usize)>,
}

fn lex(src: &str) -> Lexed {
    let chars: Vec<char> = src.chars().collect();
    let mut is_code = vec![true; chars.len()];
    let mut strings = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                is_code[i] = false;
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                is_code[i] = false;
                i += 1;
            }
            mark(&mut is_code, i, i + 2);
            i += 2;
        } else if c == 'r' && (next == Some('"') || next == Some('#')) && !prev_is_ident(&chars, i)
        {
            // Raw strings r"…" / r#"…"#
            let start = i;
            let mut j = i + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) != Some(&'"') {
                i += 1;
                continue;
            }
            j += 1;
            loop {
                if j >= chars.len() {
                    break;
                }
                if chars[j] == '"' && (0..hashes).all(|h| chars.get(j + 1 + h) == Some(&'#')) {
                    j += 1 + hashes;
                    break;
                }
                j += 1;
            }
            mark(&mut is_code, start, j);
            strings.push((start, j));
            i = j;
        } else if c == '"' {
            let start = i;
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            j += 1;
            mark(&mut is_code, start, j);
            strings.push((start, j.min(chars.len())));
            i = j;
        } else if c == '\'' {
            // Character literals 'x' / '\n'; lifetimes 'a are not handled
            if next == Some('\\') && chars.get(i + 3) == Some(&'\'') {
                mark(&mut is_code, i, i + 4);
                i += 4;
            } else if chars.get(i + 2) == Some(&'\'') {
                mark(&mut is_code, i, i + 3);
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    Lexed {
        chars,
        is_code,
        strings,
    }
}

fn prev_is_ident(chars: &[char], i: usize) -> bool {
    i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')
}

fn mark(is_code: &mut [bool], from: usize, to: usize) {
    let to = to.min(is_code.len());
    for v in is_code.iter_mut().take(to).skip(from) {
        *v = false;
    }
}

/// Name of the call before the innermost unclosed parenthesis around index `at`, such as `tr!` or
/// `expect`.
fn enclosing_call(lexed: &Lexed, at: usize) -> Option<String> {
    let mut depth = 0i32;
    let mut i = at;
    while i > 0 {
        i -= 1;
        if !lexed.is_code[i] {
            continue;
        }
        match lexed.chars[i] {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '(' => {
                let mut j = i;
                while j > 0 && lexed.chars[j - 1].is_whitespace() {
                    j -= 1;
                }
                let end = j;
                while j > 0
                    && (lexed.chars[j - 1].is_alphanumeric()
                        || matches!(lexed.chars[j - 1], '_' | '!'))
                {
                    j -= 1;
                }
                return Some(lexed.chars[j..end].iter().collect());
            }
            '[' | '{' => return None,
            _ => {}
        }
    }
    None
}

/// Ranges of the items marked `#[cfg(test)]` (test modules, test functions): from the attribute to
/// the closing `}` of the item, or to the `;` for items without braces (such as `use`). There may be
/// production code after a test module, which is scanned as usual.
fn test_items(lexed: &Lexed) -> Vec<(usize, usize)> {
    let attr: Vec<char> = "#[cfg(test)]".chars().collect();
    let chars = &lexed.chars;
    let code = |k: usize| lexed.is_code[k];
    let mut ranges = Vec::new();
    let mut i = 0;
    while i + attr.len() <= chars.len() {
        if !(code(i) && chars[i..i + attr.len()] == attr[..]) {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + attr.len();
        // Find the start of the item body: the first `{` or `;` outside parentheses and brackets
        let mut nesting = 0i32;
        while j < chars.len() {
            if code(j) {
                match chars[j] {
                    '(' | '[' => nesting += 1,
                    ')' | ']' => nesting -= 1,
                    '{' | ';' if nesting == 0 => break,
                    _ => {}
                }
            }
            j += 1;
        }
        if j < chars.len() && chars[j] == '{' {
            let mut depth = 0i32;
            while j < chars.len() {
                if code(j) {
                    match chars[j] {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                j += 1;
            }
        }
        let end = (j + 1).min(chars.len());
        ranges.push((start, end));
        i = end;
    }
    ranges
}

/// Lines with Chinese outside `tr!` literals and test code, as `line number: text`.
fn offenders(src: &str) -> Vec<String> {
    let lexed = lex(src);
    let mut allowed = test_items(&lexed);
    allowed.extend(
        lexed
            .strings
            .iter()
            .filter(|&&(s, _)| enclosing_call(&lexed, s).as_deref() == Some("tr!")),
    );
    let mut found = Vec::new();
    let mut at = 0;
    for (n, line) in src.split('\n').enumerate() {
        let len = line.chars().count();
        let offends = line
            .chars()
            .enumerate()
            .any(|(i, c)| is_cjk(c) && !allowed.iter().any(|&(a, b)| (a..b).contains(&(at + i))));
        if offends {
            let text: String = line.trim().chars().take(60).collect();
            found.push(format!("{}: {text}", n + 1));
        }
        at += len + 1;
    }
    found
}

#[test]
fn chinese_appears_only_in_localized_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in SCANNED {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(
        files.len() > 10,
        "wrong directories scanned: only {} files found",
        files.len()
    );
    let mut problems = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if SKIPPED_FILES.contains(&rel.as_str()) {
            continue;
        }
        let src = std::fs::read_to_string(&file).unwrap();
        problems.extend(offenders(&src).into_iter().map(|p| format!("{rel}:{p}")));
    }
    assert!(
        problems.is_empty(),
        "Chinese outside tr!: write text the UI can show as tr!(zh, en, ja), and everything else \
         (comments, logs, expect/panic messages) in English:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_scanner_flags_chinese_everywhere_except_tr_and_tests() {
    let src = r#"
fn f(e: &str) -> String {
    // comment 中文
    eprintln!("log 中文");
    let _ = Some(1).expect("expect 中文");
    let _ok = tr!("中文", "English", "日本語");
    let _nested = tr!("中文 {}", "English {}", "日本語 {}", format!("{e}"));
    let _ascii = "plain";
    let _in_tr = tr!(
        "中文", // comment inside tr 中文
        "English",
        "日本語"
    );
    format!("format 中文: {e}")
}
#[cfg(test)]
mod tests {
    const X: &str = "中文";
    fn g() { let _ = ["{", "}"]; } // 中文
}
#[cfg(test)]
fn helper(_: [u8; 2]) -> &'static str { "中文" }
/// doc 中文
fn after_tests() -> String {
    "after tests 中文".into()
}
"#;
    let lines: Vec<String> = offenders(src)
        .iter()
        .map(|p| p.split(':').next().unwrap().to_string())
        .collect();
    assert_eq!(lines, ["3", "4", "5", "10", "14", "23", "25"]);
}
