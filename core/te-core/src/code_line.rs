//! What the line of code before a composition says about digits typed next: a number, or
//! Zhuyin in text (docs/issues/0029-code-mode-number-after-operator.md).
//!
//! Text before is given nearest character first, as the engine keeps it.

use crate::key::Key;

/// What the line typed so far leaves open. The engine keeps too few characters of a line to
/// look for it there.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CodeLine {
    quote: Option<char>,
    /// The quote is a triple one, which goes on after the line.
    long_quote: bool,
    /// The single quote that just closed came after a letter: with another one next, it was the
    /// apostrophe of a word (`'don't`).
    maybe_apostrophe: bool,
    comment: Option<Comment>,
    in_tag: bool,
    /// Open braces inside the tag (`onClick={() => a > b}`).
    tag_braces: u8,
    /// The last `>` ended a tag.
    ended_tag: bool,
    /// Markdown emphasis was opened.
    emphasis: bool,
    /// Chinese outside quotes and comments: the line is text with code in it.
    chinese: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comment {
    Line,
    Block,
}

/// What a number may follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NumberAfter {
    Operator,
    Bracket,
    /// `[` of an array, where `;` separates numbers.
    ArrayBracket,
    Comma,
}

/// Letters before the quote of a string, as in `f'…'` and `rb'…'`.
const STRING_PREFIXES: &str = "fFrRbBuULNtT";

/// Operators that also stand at the start of a line, and with a space on one side only.
const LOOSE_OPERATORS: &[&str] = &[
    "=", "==", "===", "!=", "!==", "<=", ">=", "=>", "+=", "-=", "*=", "/=", "%=", "**=", "&=",
    "|=", "^=", "<<=", ">>=", ">>>=", "&&=", "||=", "??=", "?=", ":=", "&&", "||",
];

/// Operators with a space on both sides or on none; with one on one side they are text, such
/// as `100% `, `**bold** ` and ` *italic*`. `|` is left out, since it also separates the cells
/// of a Markdown table.
const EVEN_OPERATORS: &[&str] = &[
    "+", "-", "*", "/", "%", "%%", "<", ">", "&", "^", "**", "<<", ">>", ">>>", "->", "<-", "??",
];

/// Operators only with a space on both sides: `<>` is also a tag, `foo?` a question.
const SPACED_OPERATORS: &[&str] = &["<>", "?"];

impl CodeLine {
    /// Adds `c`, typed after `before`.
    pub(crate) fn note(&mut self, before: &[Option<char>], c: char) {
        let at = |i: usize| before.get(i).copied().flatten();
        let after = |text: &str| {
            text.chars()
                .rev()
                .enumerate()
                .all(|(i, c)| at(i) == Some(c))
        };
        if let Some(comment) = self.comment {
            let closed = (c == '/' && after("*")) || (c == '>' && after("--"));
            if comment == Comment::Block && closed {
                self.comment = None;
            }
            return;
        }
        if let Some(quote) = self.quote {
            let escaped = before.iter().take_while(|&&c| c == Some('\\')).count() % 2 == 1;
            let tripled = at(0) == Some(quote) && at(1) == Some(quote);
            if c == quote && !escaped && (!self.long_quote || tripled) {
                self.quote = None;
                self.long_quote = false;
                self.maybe_apostrophe = c == '\'' && at(0).is_some_and(|c| c.is_ascii_alphabetic());
            }
            return;
        }
        if std::mem::take(&mut self.maybe_apostrophe) && c.is_ascii_alphabetic() {
            self.quote = Some('\'');
            return;
        }
        self.chinese |= !c.is_ascii();
        match c {
            '"' | '\'' if at(0) == Some(c) && at(1) == Some(c) => {
                self.quote = Some(c);
                self.long_quote = true;
            }
            // A fence of Markdown, whose first two were an empty pair.
            '`' if after("``") => {}
            '"' | '`' => self.quote = Some(c),
            '\'' if opens_string(before) => self.quote = Some(c),
            // Not that of a path: `src/*`, `./*`, `"$dir"/*`.
            '*' if after("/")
                && matches!(at(1), None | Some(' ' | '(' | ',' | ';' | '{' | '>')) =>
            {
                self.comment = Some(Comment::Block);
            }
            '-' if after("<!-") => self.comment = Some(Comment::Block),
            // Not that of `https://`.
            '/' if after("/") && at(1) != Some(':') => self.comment = Some(Comment::Line),
            // Not `#define`, `#[test]` and `#fff`.
            _ if after("#") && (c == ' ' || !c.is_ascii()) => self.comment = Some(Comment::Line),
            ' ' if after("--") && matches!(at(2), None | Some(' ')) => {
                self.comment = Some(Comment::Line);
            }
            // The next line of a block comment, and comments of INI, Lisp and TeX.
            ' ' if matches!(at(0), Some('*' | ';' | '%'))
                && before[1..].iter().all(|c| matches!(c, None | Some(' '))) =>
            {
                self.comment = Some(Comment::Line);
            }
            '{' if self.in_tag => self.tag_braces = self.tag_braces.saturating_add(1),
            '}' if self.in_tag => self.tag_braces = self.tag_braces.saturating_sub(1),
            '>' if self.tag_braces > 0 => self.ended_tag = false,
            '>' if !matches!(at(0), Some('=' | '-')) => {
                self.ended_tag = self.in_tag;
                self.in_tag = false;
            }
            // `i<n` was a comparison, and `*p` a pointer.
            '&' | '|' if at(0) == Some(c) && self.tag_braces == 0 => self.in_tag = false,
            ';' => {
                self.in_tag = false;
                self.tag_braces = 0;
                self.emphasis = false;
            }
            '=' => self.emphasis = false,
            _ if after("<") && at(1) != Some('<') && (c.is_ascii_alphabetic() || c == '/') => {
                self.in_tag = true;
                self.tag_braces = 0;
            }
            _ => {}
        }
        if !matches!(c, ' ' | '*') && after("*") {
            let opener = before.iter().copied().find(|&c| c != Some('*')).flatten();
            self.emphasis |= !opener.is_some_and(ends_operand);
        }
    }

    /// Takes back `deleted`, the character after `before`.
    pub(crate) fn delete(&mut self, before: &[Option<char>], deleted: char) {
        match deleted {
            '"' | '`' | '\'' if self.quote == Some(deleted) => {
                self.quote = None;
                self.long_quote = false;
            }
            '"' | '`' if self.quote.is_none() && self.comment.is_none() => {
                self.quote = Some(deleted);
            }
            '/' | '*' if before.first() == Some(&Some('/')) => self.comment = None,
            _ => {}
        }
    }

    /// The state after a key that the application acts on itself and that types nothing.
    pub(crate) fn after_key(self, key: Key) -> Self {
        match key {
            // Shortcuts such as paste, and Backspace where the text it deletes is not known:
            // mostly they leave the caret in the same place.
            Key::Char(_) | Key::Backspace => self,
            // They leave a string over the quote the editor added, but no comment.
            Key::Left | Key::Right => Self {
                comment: self.comment,
                chinese: self.chinese,
                ..Self::default()
            },
            // Quotes of one line start over, so that a wrong guess ends with it.
            Key::Enter => Self {
                quote: self.quote.filter(|&c| self.long_quote || c == '`'),
                long_quote: self.long_quote,
                comment: self.comment.filter(|&c| c == Comment::Block),
                in_tag: self.in_tag && self.tag_braces == 0,
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    /// Whether what is typed next is in a comment, in quotes or in a line of Chinese.
    pub(crate) fn is_text(&self) -> bool {
        self.comment.is_some() || self.quote.is_some() || self.chinese
    }

    /// Whether an `=` after `before` ends an operator: `x>=`, `n!=`, `x+=`.
    pub(crate) fn takes_equals(&self, before: &[Option<char>]) -> bool {
        match *before {
            [Some(mark), Some(operand), ..] => {
                "<>!+*%&^".contains(mark)
                    && ends_operand(operand)
                    && !(mark == '>' && self.ended_tag)
                    && !self.is_text()
            }
            _ => false,
        }
    }

    /// What `before` ends with, maybe before spaces, when a number is expected after it.
    pub(crate) fn number_after(&self, before: &str) -> Option<NumberAfter> {
        if self.is_text() {
            return None;
        }
        // The sign of a number whose digits were already typed, and a reference to it: `= -5`,
        // `(&94`.
        let before = before
            .strip_prefix(['-', '+', '&'])
            .filter(|rest| rest.starts_with([' ', '(', '[', '{', ',', '=']))
            .unwrap_or(before);
        let nearest = before.trim_start_matches(' ');
        let space_after = nearest.len() < before.len();
        let last_of = |operand: &str| operand.trim_start_matches(' ').chars().next();
        if let Some(operand) = nearest.strip_prefix(',') {
            return last_of(operand).map(|_| NumberAfter::Comma);
        }
        if let Some(operand) = nearest.strip_prefix('[') {
            // `= [1; 5]` and `vec![1; 5]`, but not `[檔案](a.md)`.
            let is_array = matches!(last_of(operand), Some('=' | '(' | '[' | ',' | '&'))
                || operand
                    .strip_prefix('!')
                    .and_then(last_of)
                    .is_some_and(ends_operand);
            return Some(if is_array {
                NumberAfter::ArrayBracket
            } else {
                NumberAfter::Bracket
            });
        }
        if nearest.starts_with(['(', '{']) {
            return Some(NumberAfter::Bracket);
        }
        let operand = nearest.trim_start_matches(|c| "=+-*/%<>&|^!:?".contains(c));
        let mark = &nearest[..nearest.len() - operand.len()];
        // Operators on each element: `x .* 94`.
        let operand = operand.trim_start_matches('.');
        let is_in = |operators: &[&str]| operators.iter().any(|o| o.chars().rev().eq(mark.chars()));
        // Marks alone before it on the line are a list or a quote of Markdown.
        let last = last_of(operand.trim_start_matches([' ', '-', '*', '+', '>']))
            .and_then(|_| last_of(operand));
        let is_operator = is_in(LOOSE_OPERATORS)
            || match (last, operand.starts_with(' '), space_after) {
                (Some(_), true, true) => {
                    is_in(EVEN_OPERATORS)
                        || is_in(SPACED_OPERATORS)
                        || (mark == ":" && operand.contains(" ? "))
                }
                (Some(last), false, false) => {
                    is_in(EVEN_OPERATORS)
                        && (ends_operand(last) || matches!(last, '"' | '\''))
                        && !(mark == ">" && self.ended_tag)
                        && !(mark.starts_with('*') && self.emphasis)
                        // `100%`
                        && !(mark == "%" && last.is_ascii_digit())
                }
                _ => false,
            };
        is_operator.then_some(NumberAfter::Operator)
    }
}

impl NumberAfter {
    /// Whether `keys` are a number there and not Zhuyin. Text often goes on after a comma in
    /// words whose keys look like a fraction or two numbers (`OK, 正常` is `5/4t;6`).
    pub(crate) fn takes(self, keys: &str) -> bool {
        let marks = match self {
            Self::Operator | Self::Bracket => "-./",
            Self::ArrayBracket => "-./;",
            Self::Comma => "-.",
        };
        keys.chars()
            .all(|c| c.is_ascii_digit() || marks.contains(c))
    }
}

fn ends_operand(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | ')' | ']')
}

/// Whether a single quote after `before` opens a string. After a letter it is an apostrophe or
/// follows the prefix of a string, after `&` and `<` it starts a lifetime of Rust.
fn opens_string(before: &[Option<char>]) -> bool {
    let is_word = |c: &char| c.is_ascii_alphanumeric() || *c == '_';
    let word: Vec<char> = before.iter().map_while(|&c| c.filter(is_word)).collect();
    match word.as_slice() {
        [] => !matches!(before.first(), Some(Some('&' | '<'))),
        [_] | [_, _] => word.iter().all(|&c| STRING_PREFIXES.contains(c)),
        _ => false,
    }
}
