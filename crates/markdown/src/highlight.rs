//! Colors for code. Only words, strings, numbers and comments are told apart,
//! which needs no grammar and works for code that is still being written.
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Keyword,
    Text,
    Number,
    Comment,
    /// Lines added and removed in a diff.
    Added,
    Removed,
}
struct Language {
    /// Start of a comment to the end of the line.
    line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    words: &'static str,
    /// Keywords in any case.
    loose: bool,
}
const C: Language = Language {
    line: &["//"],
    block: Some(("/*", "*/")),
    quotes: "\"'",
    words: "",
    loose: false,
};
const HASH: Language = Language {
    line: &["#"],
    block: None,
    ..C
};
/// Longer code stays without colors.
const LONGEST: usize = 200_000;

fn language(name: &str) -> Option<Language> {
    Some(match name.to_ascii_lowercase().as_str() {
        "rust" | "rs" => Language {
            words: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type union unsafe use where while",
            ..C
        },
        "js" | "javascript" | "jsx" | "mjs" | "ts" | "typescript" | "tsx" => Language {
            quotes: "\"'`",
            words: "abstract any as async await boolean break case catch class const continue debugger declare default delete do else enum export extends false finally for from function get if implements import in infer instanceof interface keyof let namespace never new null number object of private protected public readonly return satisfies set static string super switch this throw true try type typeof undefined unknown var void while with yield",
            ..C
        },
        "c" | "h" | "cpp" | "c++" | "cc" | "hpp" | "cxx" | "glsl" | "hlsl" | "wgsl" => Language {
            words: "alignas alignof auto bool break case catch char class const constexpr continue decltype default delete do double else enum explicit extern false float for friend goto if inline int long mutable namespace new noexcept nullptr operator override private protected public register return short signed sizeof static struct switch template this throw true try typedef typename union unsigned using virtual void volatile while",
            ..C
        },
        "cs" | "csharp" | "c#" => Language {
            words: "abstract as async await base bool break byte case catch char class const continue decimal default delegate do double else enum event false finally fixed float for foreach get if in init int interface internal is lock long namespace new null object out override params private protected public readonly record ref return sealed set short static string struct switch this throw true try typeof uint ulong using var virtual void when where while yield",
            ..C
        },
        "java" | "kotlin" | "kt" | "swift" | "scala" | "dart" => Language {
            words: "abstract as assert boolean break by byte case catch char class companion const continue data def default defer do double else enum extends false final finally float for fun func guard if implements import in init inner instanceof int interface internal is lateinit let long new nil null object open operator override package private protected protocol public return sealed self short static struct super suspend switch synchronized this throw throws trait true try typealias val var void volatile when where while",
            ..C
        },
        "go" | "golang" => Language {
            quotes: "\"'`",
            words: "any bool break byte case chan const continue default defer else error fallthrough false float32 float64 for func go goto if import int int32 int64 interface map nil package range return rune select string struct switch true type uint uint32 uint64 var",
            ..C
        },
        "php" => Language {
            line: &["//", "#"],
            words: "abstract and array as break case catch class clone const continue declare default do echo else elseif empty extends false final finally fn for foreach function global if implements include instanceof interface isset match namespace new null or private protected public readonly require return static switch throw trait true try unset use var while yield",
            ..C
        },
        "py" | "python" => Language {
            words: "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return self True try while with yield",
            ..HASH
        },
        "rb" | "ruby" => Language {
            words: "alias and begin break case class def defined do else elsif end ensure false for if in module next nil not or redo require rescue retry return self super then true undef unless until when while yield",
            ..HASH
        },
        "sh" | "bash" | "shell" | "zsh" | "console" | "dockerfile" | "docker" | "make"
        | "makefile" => Language {
            words: "case cd do done echo elif else esac exit export fi for function if in local read return set shift source sudo then unset until while ADD ARG CMD COPY ENTRYPOINT ENV EXPOSE FROM RUN USER VOLUME WORKDIR",
            ..HASH
        },
        "ps1" | "powershell" | "pwsh" => Language {
            block: Some(("<#", "#>")),
            words: "begin break catch class continue do else elseif end exit filter finally for foreach function if in param process return switch throw trap try until using while",
            loose: true,
            ..HASH
        },
        "sql" | "sqlite" | "postgresql" | "mysql" => Language {
            line: &["--"],
            words: "add all alter and as asc begin between by cascade case check column commit constraint create cross default delete desc distinct drop else end exists false foreign from full group having if in index inner insert integer into is join key left like limit not null offset on or order outer primary references returning right rollback select set table text then transaction trigger true union unique update using values varchar view when where with",
            loose: true,
            ..C
        },
        "json" | "jsonc" | "json5" => Language {
            words: "true false null",
            ..C
        },
        "yaml" | "yml" | "toml" | "ini" | "conf" | "properties" => Language {
            words: "true false null yes no on off",
            ..HASH
        },
        "lua" => Language {
            line: &["--"],
            block: None,
            words: "and break do else elseif end false for function goto if in local nil not or repeat return then true until while",
            ..C
        },
        "css" | "scss" | "less" => Language {
            words: "important media import keyframes supports font-face from to",
            ..C
        },
        "html" | "xml" | "svg" | "vue" => Language {
            line: &[],
            block: Some(("<!--", "-->")),
            quotes: "\"",
            ..C
        },
        _ => return None,
    })
}

/// Parts of code with a meaning, in order and without overlap. Nothing for a
/// language that is not known.
///
/// ```
/// use nativyra_markdown::{Token, highlight};
/// let found = highlight("rust", "let a = 1; // one");
/// assert_eq!(found[0], (0..3, Token::Keyword));
/// assert_eq!(found[2], (11..17, Token::Comment));
/// ```
pub fn highlight(name: &str, code: &str) -> Vec<(Range<usize>, Token)> {
    if code.len() > LONGEST {
        return Vec::new();
    }
    if matches!(name, "diff" | "patch") {
        return changes(code);
    }
    let Some(language) = language(name) else {
        return Vec::new();
    };
    let markup = matches!(language.block, Some(("<!--", _)));
    let loose = language.loose;
    let keyword = |word: &str| {
        let same = |k: &str| k == word || loose && k.eq_ignore_ascii_case(word);
        language.words.split(' ').any(same)
    };
    let mut out = Vec::new();
    let mut at = 0;
    // What the last character was, to find the start of words.
    let mut inside = false;
    while let Some(c) = code[at..].chars().next() {
        let rest = &code[at..];
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (length, token) = if let Some((open, close)) = language.block
            && rest.starts_with(open)
        {
            let end = rest[open.len()..].find(close);
            let end = end.map_or(rest.len(), |e| open.len() + e + close.len());
            (end, Some(Token::Comment))
        } else if language.line.iter().any(|l| rest.starts_with(l)) && !(inside && c == '#') {
            (rest.find('\n').unwrap_or(rest.len()), Some(Token::Comment))
        } else if language.quotes.contains(c) && !(inside && c == '\'') {
            match quoted(rest, c, name) {
                Some(end) => (end, Some(Token::Text)),
                None => (1, None),
            }
        } else if markup && c == '<' {
            let name = rest[1..].find(|c: char| !(word(c) || "/!?-:.".contains(c)));
            let end = name.map_or(rest.len(), |n| n + 1);
            (end, (end > 1).then_some(Token::Keyword))
        } else if c.is_ascii_digit() && !inside {
            let end = rest.find(|c: char| !(word(c) || c == '.'));
            (end.unwrap_or(rest.len()), Some(Token::Number))
        } else if word(c) {
            let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
            let found = !inside && !markup && keyword(&rest[..end]);
            (end, found.then_some(Token::Keyword))
        } else {
            (c.len_utf8(), None)
        };
        if let Some(token) = token {
            out.push((at..at + length, token));
        }
        inside = code[at..at + length].chars().next_back().is_some_and(word);
        at += length;
    }
    out
}
/// Length of a string literal at the start. One that is not closed ends with
/// its line.
fn quoted(rest: &str, quote: char, name: &str) -> Option<usize> {
    let triple = ["\"\"\"", "'''"].into_iter().find(|t| rest.starts_with(t));
    if let Some(triple) = triple {
        let end = rest[3..].find(triple);
        return Some(end.map_or(rest.len(), |e| e + 6));
    }
    let mut escaped = false;
    let mut end = None;
    for (i, c) in rest.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' if quote != '`' => {
                end = Some((i, false));
                break;
            }
            c if c == quote => {
                end = Some((i + 1, true));
                break;
            }
            _ => {}
        }
    }
    let (end, closed) = end.unwrap_or((rest.len(), false));
    // A lifetime is no string.
    let character = rest[1..end].starts_with('\\') || rest[..end].chars().count() == 3;
    if quote == '\'' && matches!(name, "rust" | "rs") && !(closed && character) {
        return None;
    }
    Some(end)
}
fn changes(code: &str) -> Vec<(Range<usize>, Token)> {
    let mut at = 0;
    let lines = code.split_inclusive('\n').filter_map(|line| {
        let start = at;
        at += line.len();
        let token = match line.as_bytes().first()? {
            b'+' => Token::Added,
            b'-' => Token::Removed,
            b'@' => Token::Comment,
            _ => return None,
        };
        Some((start..start + line.trim_end().len(), token))
    });
    lines.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parts<'a>(name: &str, code: &'a str) -> Vec<(&'a str, Token)> {
        let found = highlight(name, code);
        assert!(found.windows(2).all(|w| w[0].0.end <= w[1].0.start));
        found.into_iter().map(|(r, t)| (&code[r], t)).collect()
    }
    #[test]
    fn languages_differ() {
        use Token::*;
        assert_eq!(
            parts("rs", "fn f<'a>(x: &'a str) { '\\n'; 'ş'; \"a\\\"b\" } // é"),
            [
                ("fn", Keyword),
                ("'\\n'", Text),
                ("'ş'", Text),
                ("\"a\\\"b\"", Text),
                ("// é", Comment)
            ]
        );
        assert_eq!(
            parts("python", "def a1(): return '''x\ny''' # z"),
            [
                ("def", Keyword),
                ("return", Keyword),
                ("'''x\ny'''", Text),
                ("# z", Comment)
            ]
        );
        assert_eq!(
            parts("SQL", "Select 1.5 -- x\nFROM t"),
            [
                ("Select", Keyword),
                ("1.5", Number),
                ("-- x", Comment),
                ("FROM", Keyword)
            ]
        );
        assert_eq!(
            parts("html", "<a href=\"x\">for</a><!-- 1 -->"),
            [
                ("<a", Keyword),
                ("\"x\"", Text),
                ("</a", Keyword),
                ("<!-- 1 -->", Comment)
            ]
        );
        assert_eq!(
            parts("diff", "+a\n b\n-c"),
            [("+a", Added), ("-c", Removed)]
        );
        assert_eq!(
            parts("bash", "echo $# don't"),
            [("echo", Keyword), ("# don't", Comment)]
        );
        assert!(parts("klingon", "if 1").is_empty());
    }
    #[test]
    fn every_beginning_of_code_works() {
        let code = "/* ğ */ let s = `a\n${b}`; 'x\\'y' \"\"\" <é <!-- 0x1F # -- ";
        for name in ["rust", "ts", "py", "html", "sql", "ps1", "diff", "go"] {
            for (end, _) in code.char_indices() {
                parts(name, &code[..end]);
            }
        }
    }
}
