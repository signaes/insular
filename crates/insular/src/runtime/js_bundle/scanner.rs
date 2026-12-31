//! Lexical scanner for concatenated bundle modules.
//!
//! The scanner only needs to distinguish JavaScript literals, comments and
//! regular-expression literals from structural punctuation so module border
//! stripping and template-expression skipping do not desynchronize on
//! characters such as `;`, `{` or `}` inside a regex.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenKind {
    Whitespace,
    Comment,
    Literal,
    Identifier,
    Number,
    OpenBrace,
    CloseBrace,
    Semicolon,
    Other,
}

pub(super) struct Token {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) kind: TokenKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParenKind {
    Control,
    Expression,
    FunctionParams(bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BraceKind {
    Block,
    Object,
    ArrowBody,
    FunctionBody(bool),
    ClassBody(bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrevToken {
    Start,
    Value,
    Operator,
    Arrow,
    ControlKeyword,
    BlockKeyword,
    OpenParen,
    CloseParen,
    OpenBracket,
    Comma,
    Colon,
    Semicolon,
    Dot,
}

pub(super) struct Lexer<'a> {
    source: &'a str,
    index: usize,
    prev: PrevToken,
    regex_allowed: bool,
    statement_start: bool,
    parens: Vec<ParenKind>,
    braces: Vec<BraceKind>,
    pending_function: Option<bool>,
    pending_class: Option<bool>,
    pending_body: Option<BraceKind>,
}

impl<'a> Lexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            index: 0,
            prev: PrevToken::Start,
            regex_allowed: true,
            statement_start: true,
            parens: Vec::new(),
            braces: Vec::new(),
            pending_function: None,
            pending_class: None,
            pending_body: None,
        }
    }

    pub(super) fn new_at(source: &'a str, index: usize) -> Self {
        let mut lexer = Self::new(source);
        lexer.index = index;
        lexer
    }

    pub(super) fn reset(&mut self, index: usize) {
        self.index = index;
        self.prev = PrevToken::Semicolon;
        self.regex_allowed = true;
        self.statement_start = true;
        self.parens.clear();
        self.braces.clear();
        self.pending_function = None;
        self.pending_class = None;
        self.pending_body = None;
    }

    pub(super) fn next_token(&mut self) -> Option<Token> {
        let source = self.source;
        let bytes = source.as_bytes();

        if self.index >= bytes.len() {
            return None;
        }

        let start = self.index;
        let byte = bytes[start];

        if byte.is_ascii_whitespace() {
            let mut end = start + 1;

            while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                end += 1;
            }

            self.index = end;

            return Some(Token {
                start,
                end,
                kind: TokenKind::Whitespace,
            });
        }

        if matches!(byte, b'"' | b'\'' | b'`') {
            let end = skip_literal(source, start);
            self.index = end;
            self.on_value();

            return Some(Token {
                start,
                end,
                kind: TokenKind::Literal,
            });
        }

        if byte == b'/' && matches!(bytes.get(start + 1), Some(b'/' | b'*')) {
            let end = skip_comment(bytes, start);
            self.index = end;

            return Some(Token {
                start,
                end,
                kind: TokenKind::Comment,
            });
        }

        if byte.is_ascii_digit()
            || (byte == b'.' && bytes.get(start + 1).is_some_and(|b| b.is_ascii_digit()))
        {
            let end = scan_number(bytes, start);
            self.index = end;
            self.on_value();

            return Some(Token {
                start,
                end,
                kind: TokenKind::Number,
            });
        }

        let leading = source[start..].chars().next().unwrap_or('\0');

        if is_identifier_start(leading) {
            let base = start + leading.len_utf8();
            let mut end = base;

            for (offset, character) in source[base..].char_indices() {
                if !is_identifier_continue(character) {
                    break;
                }

                end = base + offset + character.len_utf8();
            }

            self.index = end;
            self.on_word(&source[start..end]);

            return Some(Token {
                start,
                end,
                kind: TokenKind::Identifier,
            });
        }

        if byte == b'/' {
            if self.regex_allowed
                && let Some(end) = scan_regex(source, start)
            {
                self.index = end;
                self.on_value();

                return Some(Token {
                    start,
                    end,
                    kind: TokenKind::Literal,
                });
            }

            let end = if bytes.get(start + 1) == Some(&b'=') {
                start + 2
            } else {
                start + 1
            };
            self.index = end;
            self.operator();

            return Some(Token {
                start,
                end,
                kind: TokenKind::Other,
            });
        }

        let (end, kind) = self.punctuation(start);
        self.index = end;

        Some(Token { start, end, kind })
    }

    fn on_value(&mut self) {
        self.prev = PrevToken::Value;
        self.regex_allowed = false;
        self.statement_start = false;
    }

    fn operator(&mut self) {
        self.prev = PrevToken::Operator;
        self.regex_allowed = true;
        self.statement_start = false;
    }

    fn on_word(&mut self, word: &str) {
        if word == "await" && self.prev == PrevToken::ControlKeyword {
            return;
        }

        match word {
            "if" | "while" | "for" | "with" | "switch" | "catch" => {
                self.prev = PrevToken::ControlKeyword;
                self.regex_allowed = false;
                self.statement_start = false;
            }
            "else" | "do" | "try" | "finally" => {
                self.prev = PrevToken::BlockKeyword;
                self.regex_allowed = true;
                self.statement_start = true;
            }
            "return" | "throw" | "case" | "delete" | "void" | "typeof" | "new" | "in"
            | "instanceof" | "yield" | "of" | "extends" | "default" => {
                self.operator();
            }
            "function" => {
                self.pending_function = Some(self.statement_start);
                self.prev = PrevToken::Value;
                self.regex_allowed = false;
                self.statement_start = false;
            }
            "class" => {
                self.pending_class = Some(self.statement_start);
                self.prev = PrevToken::Value;
                self.regex_allowed = false;
                self.statement_start = false;
            }
            "async" => {
                self.prev = PrevToken::Value;
                self.regex_allowed = false;
            }
            _ => self.on_value(),
        }
    }

    fn punctuation(&mut self, start: usize) -> (usize, TokenKind) {
        let bytes = self.source.as_bytes();
        let byte = bytes[start];

        match byte {
            b'{' => {
                self.open_brace();

                (start + 1, TokenKind::OpenBrace)
            }
            b'}' => {
                self.close_brace();

                (start + 1, TokenKind::CloseBrace)
            }
            b'(' => {
                self.open_paren();

                (start + 1, TokenKind::Other)
            }
            b')' => {
                self.close_paren();

                (start + 1, TokenKind::Other)
            }
            b'[' => {
                self.prev = PrevToken::OpenBracket;
                self.regex_allowed = true;
                self.statement_start = false;

                (start + 1, TokenKind::Other)
            }
            b']' => {
                self.on_value();

                (start + 1, TokenKind::Other)
            }
            b';' => {
                self.prev = PrevToken::Semicolon;
                self.regex_allowed = true;
                self.statement_start = true;

                (start + 1, TokenKind::Semicolon)
            }
            b',' => {
                self.prev = PrevToken::Comma;
                self.regex_allowed = true;
                self.statement_start = false;

                (start + 1, TokenKind::Other)
            }
            b':' => {
                self.prev = PrevToken::Colon;
                self.regex_allowed = true;
                self.statement_start = false;

                (start + 1, TokenKind::Other)
            }
            b'?' => {
                if bytes.get(start + 1) == Some(&b'.') {
                    self.prev = PrevToken::Dot;
                    self.regex_allowed = false;
                    self.statement_start = false;

                    (start + 2, TokenKind::Other)
                } else if bytes.get(start + 1) == Some(&b'?') {
                    self.operator();

                    (start + 2, TokenKind::Other)
                } else {
                    self.operator();

                    (start + 1, TokenKind::Other)
                }
            }
            b'.' => {
                if bytes.get(start + 1) == Some(&b'.') && bytes.get(start + 2) == Some(&b'.') {
                    self.operator();

                    (start + 3, TokenKind::Other)
                } else {
                    self.prev = PrevToken::Dot;
                    self.regex_allowed = false;
                    self.statement_start = false;

                    (start + 1, TokenKind::Other)
                }
            }
            b'=' if bytes.get(start + 1) == Some(&b'>') => {
                self.prev = PrevToken::Arrow;
                self.regex_allowed = true;
                self.statement_start = false;

                (start + 2, TokenKind::Other)
            }
            b'+' if bytes.get(start + 1) == Some(&b'+') => {
                self.on_update();

                (start + 2, TokenKind::Other)
            }
            b'-' if bytes.get(start + 1) == Some(&b'-') => {
                self.on_update();

                (start + 2, TokenKind::Other)
            }
            _ => {
                let end = start + next_char_len(self.source, start);
                self.operator();

                (end, TokenKind::Other)
            }
        }
    }

    fn on_update(&mut self) {
        self.prev = PrevToken::Value;
        self.regex_allowed = false;
        self.statement_start = false;
    }

    fn open_paren(&mut self) {
        let kind = if let Some(declaration) = self.pending_function.take() {
            ParenKind::FunctionParams(declaration)
        } else if self.prev == PrevToken::ControlKeyword {
            ParenKind::Control
        } else {
            ParenKind::Expression
        };

        self.parens.push(kind);
        self.prev = PrevToken::OpenParen;
        self.regex_allowed = true;
        self.statement_start = false;
    }

    fn close_paren(&mut self) {
        let kind = self.parens.pop().unwrap_or(ParenKind::Expression);

        match kind {
            ParenKind::Control => {
                self.regex_allowed = true;
                self.statement_start = true;
            }
            ParenKind::FunctionParams(declaration) => {
                self.pending_body = Some(BraceKind::FunctionBody(declaration));
                self.regex_allowed = false;
                self.statement_start = false;
            }
            ParenKind::Expression => {
                self.regex_allowed = false;
                self.statement_start = false;
            }
        }

        self.prev = PrevToken::CloseParen;
    }

    fn open_brace(&mut self) {
        let kind = if let Some(body) = self.pending_body.take() {
            body
        } else if let Some(declaration) = self.pending_class.take() {
            BraceKind::ClassBody(declaration)
        } else if self.prev == PrevToken::Arrow {
            BraceKind::ArrowBody
        } else if self.statement_start
            || matches!(self.prev, PrevToken::CloseParen | PrevToken::BlockKeyword)
        {
            BraceKind::Block
        } else {
            BraceKind::Object
        };

        self.braces.push(kind);
        self.prev = PrevToken::OpenParen;
        self.regex_allowed = true;
        self.statement_start = matches!(
            kind,
            BraceKind::Block
                | BraceKind::ArrowBody
                | BraceKind::FunctionBody(_)
                | BraceKind::ClassBody(_)
        );
    }

    fn close_brace(&mut self) {
        let kind = self.braces.pop().unwrap_or(BraceKind::Block);

        match kind {
            BraceKind::Block | BraceKind::FunctionBody(true) | BraceKind::ClassBody(true) => {
                self.regex_allowed = true;
                self.statement_start = true;
            }
            BraceKind::Object
            | BraceKind::ArrowBody
            | BraceKind::FunctionBody(false)
            | BraceKind::ClassBody(false) => {
                self.regex_allowed = false;
                self.statement_start = false;
            }
        }

        self.prev = PrevToken::Value;
    }
}

fn is_identifier_start(character: char) -> bool {
    character == '_' || character == '$' || character.is_alphabetic()
}

fn is_identifier_continue(character: char) -> bool {
    is_identifier_start(character)
        || character.is_numeric()
        || matches!(character, '\u{200c}' | '\u{200d}')
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut index = start;

    if bytes[index] == b'.' {
        index += 1;
    }

    while index < bytes.len() {
        let byte = bytes[index];

        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'$') {
            index += 1;
            continue;
        }

        if matches!(byte, b'+' | b'-') && matches!(bytes.get(index - 1), Some(b'e' | b'E')) {
            index += 1;
            continue;
        }

        break;
    }

    index
}

fn next_char_len(source: &str, index: usize) -> usize {
    source[index..]
        .chars()
        .next()
        .map(char::len_utf8)
        .unwrap_or(0)
}

pub(super) fn skip_literal(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let quote = bytes[start];
    let mut index = start + 1;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte == b'\\' {
            index += 1;
            index += next_char_len(source, index);
            continue;
        }

        if quote == b'`' && byte == b'$' && bytes.get(index + 1) == Some(&b'{') {
            index = skip_template_expression(source, index + 2);
            continue;
        }

        if byte == quote {
            return index + 1;
        }

        index += next_char_len(source, index);
    }

    bytes.len()
}

fn skip_template_expression(source: &str, start: usize) -> usize {
    let mut lexer = Lexer::new_at(source, start);
    lexer.statement_start = false;
    let mut depth = 1usize;

    while let Some(token) = lexer.next_token() {
        match token.kind {
            TokenKind::OpenBrace => depth += 1,
            TokenKind::CloseBrace => {
                depth -= 1;

                if depth == 0 {
                    return token.start;
                }
            }
            _ => {}
        }
    }

    source.len()
}

fn scan_regex(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    let mut in_class = false;

    while index < bytes.len() {
        let byte = bytes[index];

        if matches!(byte, b'\n' | b'\r') {
            return None;
        }

        if byte == b'\\' {
            index += 1;
            let escaped = source[index..].chars().next()?;

            if matches!(escaped, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                return None;
            }

            index += escaped.len_utf8();
            continue;
        }

        if in_class {
            if byte == b']' {
                in_class = false;
            }

            index += next_char_len(source, index);
            continue;
        }

        if byte == b'[' {
            in_class = true;
            index += 1;
            continue;
        }

        if byte == b'/' {
            index += 1;

            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'_' | b'$'))
            {
                index += 1;
            }

            return Some(index);
        }

        index += next_char_len(source, index);
    }

    None
}

fn skip_comment(bytes: &[u8], start: usize) -> usize {
    if bytes.get(start + 1) == Some(&b'*') {
        let mut index = start + 2;

        while index + 1 < bytes.len() {
            if bytes[index] == b'*' && bytes[index + 1] == b'/' {
                return index + 2;
            }

            index += 1;
        }

        return bytes.len();
    }

    let mut index = start + 2;

    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }

    index
}
