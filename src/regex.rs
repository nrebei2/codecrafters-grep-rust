use std::{
    char,
    fmt::Display,
    iter::Peekable,
    num::ParseIntError,
    str::{CharIndices, FromStr},
};
use thiserror::Error;

#[derive(Debug, Clone)]
pub enum Class {
    Literal(char),
    Word,
    NWord,
    Digit,
    NDigit,
    Space,
    NSpace,
    Boundary,
    NBoundary,
}

impl Class {
    pub fn match_char(&self, c: char) -> bool {
        match self {
            Self::Literal(d) => c == *d,
            Self::Word => c.is_ascii_alphanumeric() || c == '_',
            Self::NWord => !Self::Word.match_char(c),
            Self::Digit => c.is_ascii_digit(),
            Self::NDigit => !Self::Digit.match_char(c),
            Self::Space => c.is_ascii_whitespace(),
            Self::NSpace => !Self::Space.match_char(c),
            _ => panic!("Not applicable"),
        }
    }
}

impl Display for Class {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Literal(c) => write!(f, "{c}"),
            Self::Word => write!(f, "\\w"),
            Self::NWord => write!(f, "\\W"),
            Self::Digit => write!(f, "\\d"),
            Self::NDigit => write!(f, "\\D"),
            Self::Space => write!(f, "\\s"),
            Self::NSpace => write!(f, "\\S"),
            Self::Boundary => write!(f, "\\b"),
            Self::NBoundary => write!(f, "\\B"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Set {
    pub ranges: Vec<(char, char)>,
    pub characters: Vec<Class>,
    pub negated: bool,
}

#[derive(Debug, Clone)]
pub enum CharacterMatcher {
    Dot,       // .
    End,       // $
    Beginning, // ^
    Epsilon,
    BackRef(u32), // \n
    MatchClass(Class),
    MatchSet(Set),
}

type RPtr = Box<Regex>;

// AST
// TODO: maybe switch to vector store + indices instead of Box pointers
#[derive(Debug, Clone)]
pub enum Regex {
    Matcher(CharacterMatcher),
    Group(u32, RPtr),
    Sum(RPtr, RPtr), // |: Precedence level 0
    Cat(RPtr, RPtr), // Precedence level 1
    Star(RPtr),      // *: Precedence level 2
}

#[derive(Error, Debug)]
pub enum RegexParseError {
    #[error("Unmatched opening/closing parentheses")]
    UnmatchedParentheses,
    #[error("Unmatched opening bracket")]
    UnmatchedBracket,
    #[error("Dangling backslash")]
    DanglingBackslash,
    #[error("Invalid target for quantifier {0}")]
    InvalidTarget(char),
    #[error("Invalid range {0}-{1}")]
    InvalidRange(Class, Class),
    #[error("Reference to non-existent group {0}")]
    NonExistentReference(u32),
    #[error("Empty character set")]
    EmptyCharacterSet,
    #[error("Quantifier minimum is greater than maximum")]
    QuantifierMinMax,
    #[error("Maximum quantifier {{n}} value is 255")]
    QuantifierOverload,
}

struct RegexParser<'a> {
    regex: &'a str,
    regex_iter: Peekable<CharIndices<'a>>,
    groups_processed: u32,
}

impl<'a> RegexParser<'a> {
    fn new(regex: &'a str) -> Self {
        Self {
            regex,
            regex_iter: regex.char_indices().peekable(),
            groups_processed: 0,
        }
    }

    fn next(&mut self) -> Option<char> {
        self.regex_iter.next().map(|v| v.1)
    }

    fn peek(&mut self) -> Option<char> {
        self.regex_iter.peek().map(|v| v.1)
    }

    /// outputs remaining string
    fn as_str(&mut self) -> &'a str {
        let Some(idx) = self.regex_iter.peek().map(|v| v.0) else {
            return "";
        };

        &self.regex[idx..]
    }

    fn parse_set(&mut self) -> Result<Set, RegexParseError> {
        self.next(); // '['

        let negated = if self.peek() == Some('^') {
            self.next();
            true
        } else {
            false
        };

        let mut ranges = vec![];
        let mut characters = vec![];

        loop {
            match self.peek() {
                Some(']') => {
                    self.next();
                    break;
                }
                Some('-') => {
                    self.next();
                    if characters.is_empty() {
                        characters.push(Class::Literal('-'));
                    } else {
                        // Try to complete the range
                        match self.peek() {
                            Some(c) if c != ']' => {
                                match (characters.pop().unwrap(), self.parse_class()?) {
                                    (Class::Literal(start), Class::Literal(last))
                                        if start <= last =>
                                    {
                                        ranges.push((start, last));
                                    }
                                    (inv_l, inv_r) => {
                                        return Err(RegexParseError::InvalidRange(inv_l, inv_r))
                                    }
                                }
                            }
                            _ => characters.push(Class::Literal('-')),
                        }
                    }
                }
                Some(_) => {
                    characters.push(self.parse_class()?);
                }
                None => return Err(RegexParseError::UnmatchedBracket),
            }
        }

        if ranges.is_empty() && characters.is_empty() {
            Err(RegexParseError::EmptyCharacterSet)
        } else {
            Ok(Set {
                ranges,
                characters,
                negated,
            })
        }
    }

    fn parse_hex(&mut self) -> char {
        match self.peek().and_then(|c| c.to_digit(16)) {
            Some(d) => {
                self.next();
                match self.peek().and_then(|c| c.to_digit(16)) {
                    Some(c) => {
                        self.next();
                        char::from_u32(d << 4 | c).unwrap() // 0..255 are valid
                    }
                    _ => char::from_u32(d).unwrap(),
                }
            }
            _ => '\x00',
        }
    }

    fn parse_class(&mut self) -> Result<Class, RegexParseError> {
        use Class::*;
        Ok(match self.next().unwrap() {
            '\\' => {
                match self.next() {
                    Some(n) => match n {
                        'w' => Word,
                        'W' => NWord,
                        'd' => Digit,
                        'D' => NDigit,
                        's' => Space,
                        'S' => NSpace,
                        'b' => Boundary,
                        'B' => NBoundary,
                        'x' => {
                            // hex
                            Literal(self.parse_hex())
                        }
                        _ => Literal(n),
                    },
                    None => return Err(RegexParseError::DanglingBackslash),
                }
            }
            c => Literal(c),
        })
    }

    fn try_parse_back_ref(&mut self) -> Result<Option<u32>, RegexParseError> {
        let mut new_iter = self.regex_iter.clone();
        new_iter.next(); // '\'

        // TODO: only up to 9 back references are supported!!!
        Ok(match new_iter.peek().and_then(|c| c.1.to_digit(10)) {
            None => None,
            Some(num) => {
                if num == 0 || num > self.groups_processed {
                    return Err(RegexParseError::NonExistentReference(num));
                } else {
                    new_iter.next();
                    self.regex_iter = new_iter; // continue with the processed iterator
                    Some(num)
                }
            }
        })
    }

    fn parse_matcher(&mut self) -> Result<CharacterMatcher, RegexParseError> {
        use CharacterMatcher::*;

        Ok(match self.peek() {
            Some(c) => match c {
                '*' | '+' | '?' => return Err(RegexParseError::InvalidTarget(c)),
                '.' => {
                    self.next();
                    Dot
                }
                '^' => {
                    self.next();
                    Beginning
                }
                '$' => {
                    self.next();
                    End
                }
                '|' => Epsilon,
                '[' => MatchSet(self.parse_set()?),
                '\\' => match self.try_parse_back_ref()? {
                    Some(num) => BackRef(num),
                    None => MatchClass(self.parse_class()?),
                },
                _ => MatchClass(self.parse_class()?),
            },
            None => Epsilon,
        })
    }

    fn parse_regex(&mut self) -> Result<Regex, RegexParseError> {
        self.parse_regex_1(0, false)
    }

    // https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html
    fn parse_regex_1(
        &mut self,
        min_precedence: usize,
        in_paren: bool,
    ) -> Result<Regex, RegexParseError> {
        let mut lhs = match self.peek() {
            Some('(') => {
                self.next();

                self.groups_processed += 1;
                let group_num = self.groups_processed;

                let lhs = self.parse_regex_1(0, true)?;
                if matches!(self.next(), Some(')')) {
                    Regex::Group(group_num, Box::new(lhs))
                } else {
                    return Err(RegexParseError::UnmatchedParentheses);
                }
            }
            Some(')') => {
                if in_paren {
                    Regex::Matcher(CharacterMatcher::Epsilon) // ()
                } else {
                    return Err(RegexParseError::UnmatchedParentheses);
                }
            }
            // No need to worry about any prefix operators, thank god!!!!
            _ => Regex::Matcher(self.parse_matcher()?),
        };
        loop {
            match self.peek() {
                None => break,
                Some(')') => {
                    if in_paren {
                        break;
                    } else {
                        return Err(RegexParseError::UnmatchedParentheses);
                    }
                }
                Some('*') => {
                    // star
                    self.next();
                    lhs = Regex::Star(Box::new(lhs));
                }
                Some('+') => {
                    // plus - hardcode r+ as rr*
                    self.next();
                    lhs = Regex::Cat(Box::new(lhs.clone()), Box::new(Regex::Star(Box::new(lhs))));
                }
                Some('?') => {
                    // zero or one - hardcode r? as ε|r
                    self.next();
                    lhs = Regex::Sum(
                        Box::new(Regex::Matcher(CharacterMatcher::Epsilon)),
                        Box::new(lhs),
                    );
                }
                Some('|') => {
                    if min_precedence > 0 {
                        break;
                    }
                    self.next();
                    // sum
                    let rhs = self.parse_regex_1(0, in_paren)?;
                    lhs = Regex::Sum(Box::new(lhs), Box::new(rhs));
                }
                Some('{') => {
                    if let Some(rep) = self.try_parse_repetition_quantifier() {
                        match rep? {
                            RepetitionOptions::Exactly(n) => {
                                let r = lhs.clone();
                                lhs = Regex::Matcher(CharacterMatcher::Epsilon);

                                // hardcode r{n} to rr...r
                                for _ in 0..n {
                                    lhs = Regex::Cat(Box::new(r.clone()), Box::new(lhs));
                                }
                            }
                            RepetitionOptions::Between(n, m) => {
                                let r = lhs.clone();
                                let r_opt = Regex::Sum(
                                    Box::new(Regex::Matcher(CharacterMatcher::Epsilon)),
                                    Box::new(r.clone()),
                                );
                                lhs = Regex::Matcher(CharacterMatcher::Epsilon);

                                // hardcode r{n, m} to rr...r(n times) r?r?..r?(m-n times)
                                for _ in 0..n {
                                    lhs = Regex::Cat(Box::new(r.clone()), Box::new(lhs));
                                }

                                for _ in 0..(m - n) {
                                    lhs = Regex::Cat(Box::new(lhs), Box::new(r_opt.clone()));
                                }
                            }
                            RepetitionOptions::AtLeast(n) => {
                                let r = lhs.clone();
                                let r_star = Regex::Star(Box::new(r.clone()));
                                lhs = Regex::Matcher(CharacterMatcher::Epsilon);

                                // hardcode r{n,} to rr...r(n times) r*
                                for _ in 0..n {
                                    lhs = Regex::Cat(Box::new(r.clone()), Box::new(lhs));
                                }

                                lhs = Regex::Cat(
                                    Box::new(lhs),
                                    Box::new(r_star),
                                );
                            }
                        }
                    } else {
                        // just concatenate {
                        let rhs = self.parse_regex_1(1, in_paren)?;
                        lhs = Regex::Cat(Box::new(lhs), Box::new(rhs));
                    }
                }
                _ => {
                    // cat
                    let rhs = self.parse_regex_1(1, in_paren)?;
                    lhs = Regex::Cat(Box::new(lhs), Box::new(rhs));
                }
            }
        }
        Ok(lhs)
    }

    fn try_parse_repetition_quantifier(
        &mut self,
    ) -> Option<Result<RepetitionOptions, RegexParseError>> {
        let mut remaining = &self.as_str()[1..]; // remove starting '{'

        // prefix must be of the form
        // 1. [Nat]}
        // 2. [Nat],}
        // 3. [Nat],[Nat]}

        let first_num = Self::get_number_prefix(&mut remaining)?;

        match remaining.as_bytes() {
            [b'}', ..] => {
                self.refresh(&remaining[1..]);
                Some(match first_num {
                    Ok(num) => Ok(RepetitionOptions::Exactly(num)),
                    _ => Err(RegexParseError::QuantifierOverload),
                })
            }
            [b',', b'}', ..] => {
                self.refresh(&remaining[2..]);
                Some(match first_num {
                    Ok(num) => Ok(RepetitionOptions::AtLeast(num)),
                    _ => Err(RegexParseError::QuantifierOverload),
                })
            }
            [b',', ..] => {
                remaining = &remaining[1..];
                let second_num = Self::get_number_prefix(&mut remaining)?;

                remaining
                    .strip_prefix('}')
                    .map(|stripped| match (first_num, second_num) {
                        (Ok(num1), Ok(num2)) => {
                            if num1 > num2 {
                                Err(RegexParseError::QuantifierMinMax)
                            } else {
                                self.refresh(stripped);
                                Ok(RepetitionOptions::Between(num1, num2))
                            }
                        }
                        _ => Err(RegexParseError::QuantifierOverload),
                    })
            }
            _ => None,
        }
    }

    fn get_number_prefix(s: &mut &str) -> Option<Result<u8, ParseIntError>> {
        if !s.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }

        let non_digit_idx = s.find(|c: char| !c.is_ascii_digit())?;
        let first = &s[..non_digit_idx];
        let num = Some(first.parse::<u8>());

        *s = &s[non_digit_idx..];
        num
    }

    fn refresh(&mut self, regex: &'a str) {
        self.regex_iter = regex.char_indices().peekable();
        self.regex = regex;
    }
}

impl FromStr for Regex {
    type Err = RegexParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        RegexParser::new(s).parse_regex()
    }
}

enum RepetitionOptions {
    Exactly(u8),
    AtLeast(u8),
    Between(u8, u8),
}

#[cfg(test)]
mod test {
    use std::str::FromStr;

    use crate::regex::{Regex, RegexParseError, RegexParser};

    #[test]
    fn parser_matcher_exhausts() {
        let run = |s| {
            let mut parser = RegexParser::new(s);
            let _ = dbg!(parser.parse_matcher());
            assert!(parser.peek().is_none()); // exhausted
        };

        run("");
        run("a");
        run("[]");
        run("[123]");
    }

    #[test]
    fn regex_groups() {
        assert!(Regex::from_str("a\\1").is_err());
        assert!(Regex::from_str("(a)\\1").is_ok());
        assert!(Regex::from_str("(a)\\0").is_err());
        assert!(Regex::from_str("(a)\\2").is_err());
        assert!(Regex::from_str("(").is_err());
        assert!(Regex::from_str("(((())))()").is_ok());
        assert!(Regex::from_str("((((abc))))()\\5").is_ok());
        assert!(Regex::from_str("('(cat) and \\2') is the same as \\1").is_ok());
    }

    #[test]
    fn regex_ranges() {
        assert!(Regex::from_str("[123456789]").is_ok());
        assert!(Regex::from_str("[12-9]").is_ok());
        assert!(Regex::from_str("[12-a]").is_ok());
        assert!(Regex::from_str("[5-7a8-91-9]").is_ok());
        assert!(Regex::from_str("[abc*|\\1]").is_ok());
        assert!(Regex::from_str("[abc*|\\1]").is_ok());
        assert!(Regex::from_str("[^abc]").is_ok());
        assert!(Regex::from_str("[^^]").is_ok());
        assert!(Regex::from_str("][a]]").is_ok());
        assert!(Regex::from_str("[a-zA-Z\\]]").is_ok());
        assert!(Regex::from_str("[\\w-]").is_ok());
        assert!(Regex::from_str("[-]").is_ok());
        assert!(Regex::from_str("[-\\w]").is_ok());
        assert!(Regex::from_str("[-a-]").is_ok());
        assert!(Regex::from_str("[---]").is_ok());
    }

    #[test]
    fn regex_repetition() {
        assert!(dbg!(Regex::from_str("ca{4,}t")).is_ok());
        assert!(Regex::from_str("ca{0}t").is_ok());
        assert!(Regex::from_str("ca{24}t").is_ok());
        assert!(Regex::from_str("ca{24,106}t").is_ok());
        assert!(Regex::from_str("ca{0,0}t").is_ok());
    }

    #[test]
    fn anchors() {
        assert!(Regex::from_str("^abc").is_ok());
        assert!(Regex::from_str("abc$").is_ok());
        assert!(Regex::from_str("^abc$").is_ok());
    }

    #[test]
    fn escaping() {
        assert!(Regex::from_str("\\.").is_ok());
        assert!(Regex::from_str("\\*").is_ok());
        assert!(Regex::from_str("\\[").is_ok());
        assert!(Regex::from_str("\\^abc\\$").is_ok());
        assert!(Regex::from_str("\\x").is_ok());
        assert!(Regex::from_str("\\xFFF").is_ok());
        assert!(Regex::from_str("\\xFz").is_ok());
    }

    #[test]
    fn precedence_levels() {
        assert!(dbg!(Regex::from_str("abc|cd*e+f?")).is_ok());
    }

    #[test]
    fn alteration() {
        assert!(dbg!(Regex::from_str(
            r#"^I see (\d (cat|dog|cow)s?(, | and )?)+$"#
        ))
        .is_ok());
    }

    #[test]
    fn parsing_errors() {
        assert!(matches!(
            Regex::from_str("[abc"),
            Err(RegexParseError::UnmatchedBracket)
        ));
        assert!(matches!(
            Regex::from_str("[abc"),
            Err(RegexParseError::UnmatchedBracket)
        ));
        assert!(matches!(
            Regex::from_str("[abc\\]c"),
            Err(RegexParseError::UnmatchedBracket)
        ));
        assert!(matches!(
            Regex::from_str("["),
            Err(RegexParseError::UnmatchedBracket)
        ));
        assert!(matches!(
            Regex::from_str("[a-z"),
            Err(RegexParseError::UnmatchedBracket)
        ));

        assert!(matches!(
            Regex::from_str("[15-2]"),
            Err(RegexParseError::InvalidRange(_, _))
        ));
        assert!(matches!(
            Regex::from_str("[1g-b]"),
            Err(RegexParseError::InvalidRange(_, _))
        ));
        assert!(matches!(
            Regex::from_str("[\\w-\\W]"),
            Err(RegexParseError::InvalidRange(_, _))
        ));
        assert!(matches!(
            Regex::from_str("[\\w-a]"),
            Err(RegexParseError::InvalidRange(_, _))
        ));
        assert!(matches!(
            Regex::from_str("[a-\\d]"),
            Err(RegexParseError::InvalidRange(_, _))
        ));

        assert!(matches!(
            Regex::from_str("(abc"),
            Err(RegexParseError::UnmatchedParentheses)
        ));
        assert!(matches!(
            Regex::from_str("abc)"),
            Err(RegexParseError::UnmatchedParentheses)
        ));

        assert!(matches!(
            Regex::from_str("\\0"),
            Err(RegexParseError::NonExistentReference(0))
        ));
        assert!(matches!(
            Regex::from_str("(abc)\\2"),
            Err(RegexParseError::NonExistentReference(2))
        ));
        assert!(matches!(
            Regex::from_str("((((abc))))()\\6"),
            Err(RegexParseError::NonExistentReference(6))
        ));

        // Invalid quantifiers
        assert!(matches!(
            Regex::from_str("*abc"),
            Err(RegexParseError::InvalidTarget('*'))
        ));
        assert!(matches!(
            Regex::from_str("?ab?c"),
            Err(RegexParseError::InvalidTarget('?'))
        ));
        assert!(matches!(
            Regex::from_str("+ab?c*"),
            Err(RegexParseError::InvalidTarget('+'))
        ));

        // Empty set
        assert!(matches!(
            Regex::from_str("[]"),
            Err(RegexParseError::EmptyCharacterSet)
        ));
        assert!(matches!(
            Regex::from_str("[^]"),
            Err(RegexParseError::EmptyCharacterSet)
        ));

        assert!(matches!(
            Regex::from_str("ca{24,12}t"),
            Err(RegexParseError::QuantifierMinMax)
        ));
        assert!(matches!(
            Regex::from_str("ca{450}t"),
            Err(RegexParseError::QuantifierOverload)
        ));

    }
}
