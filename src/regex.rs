use std::str::FromStr;
use thiserror::Error;

pub enum Class {
    Literal(char), Word, NWord, Digit, NDigit, Space, NSpace, Boundary, NBoundary
}

pub enum CharacterMatcher {
    Dot, // .
    End, // $
    Beginning, // ^
    Epsilon,
    BackRef(u8), // \n
    Class(Class),
    Set {
        ranges: Vec<(char, char)>,
        characters: Vec<Class>,
        negated: bool
    },
}

impl CharacterMatcher {
    // None => No match 
    fn matches(&self, slice: &str) -> Option<usize> {
        use self::*;
        match self {
            _ => todo!()
        }
    } 
}

type RPtr = Box<Regex>;
pub enum Regex {
    Matcher(CharacterMatcher),
    Group(RPtr),
    Sum(RPtr, RPtr),
    Cat(RPtr, RPtr),
    Star(RPtr)
}

#[derive(Error, Debug)]
pub enum RegexParseError {
    #[error("Unmatched opening parentheses")]
    UnmatchedParentheses,
    #[error("Unmatched opening bracket")]
    UnmatchedBracket,
    #[error("Dangling backslash")]
    DanglingBackslash
}

// struct RegexParser ?

impl FromStr for Regex {
    type Err = RegexParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // parser, pretty complicated
        todo!()
    }
}