use std::str::Chars;

use crate::regex::{CharacterMatcher, Class, Set};

#[derive(Debug, Clone)]
pub struct CharsImm<'a> {
    iterator: Chars<'a>,
    current: Option<char>, // last read value
    pub finished: bool,
}

impl<'a> CharsImm<'a> {
    pub fn new(str: &'a str) -> Self {
        Self {
            iterator: str.chars(),
            current: None,
            finished: false,
        }
    }

    pub fn current(&self) -> Option<char> {
        self.current
    }

    pub fn as_str(&self) -> &'a str {
        self.iterator.as_str()
    }

    // process a prefix string and update the iterator to after the prefix
    // None if prefix did not match
    fn process(&self, prefix: &str) -> Option<Self> {
        self.as_str().strip_prefix(prefix).map(|postfix| Self {
            iterator: postfix.chars(),
            current: prefix.chars().next_back(),
            finished: false,
        })
    }

    // step one character
    pub fn step(&self) -> Self {
        let mut iterator = self.iterator.clone();
        let old_cur = self.current;
        let current = iterator.next();
        Self {
            iterator,
            current,
            finished: old_cur.is_none() && current.is_none(),
        }
    }
}

#[test]
fn prev_peekable_sound() {
    let mut peek = CharsImm::new("heyo");
    assert_eq!("heyo", peek.as_str());
    assert_eq!(None, peek.current());

    peek = peek.step();
    assert_eq!(Some('h'), peek.current());
    assert_eq!("eyo", peek.as_str());

    let peek_opt = peek.process("ey");
    assert!(peek_opt.is_some());

    let peek = peek_opt.unwrap();
    assert_eq!(Some('y'), peek.current());
}

#[derive(Clone, Debug)]
pub enum GroupResult<'a> {
    None,                // We havent even considered this group yet
    Processing(&'a str), // We are currently processing this group, holds the string of the haystack before we entered
    Done(&'a str), // We have finished processing this group, holds the matched string of the group
}

#[derive(Clone, Debug)]
pub struct MatchingContext<'a> {
    pub haystack_chars: CharsImm<'a>,
    pub matches: Vec<GroupResult<'a>>, // matches[i-1] is the match for group i
}

impl<'a> MatchingContext<'a> {
    #[cfg(test)]
    fn new(haystack: &'a str) -> Self {
        Self {
            haystack_chars: CharsImm::new(haystack),
            matches: Vec::new(),
        }
    }

    pub fn set_match(&mut self, idx: usize, s: GroupResult<'a>) {
        if self.matches.len() < idx {
            self.matches.resize(idx, GroupResult::None);
        }
        self.matches[idx - 1] = s;
    }

    pub fn get_match(&self, idx: usize) -> GroupResult<'a> {
        match self.matches.get(idx - 1) {
            None => GroupResult::None,
            Some(m) => m.clone(),
        }
    }
}

pub trait Matcher {
    /// Err(v) if a match was not successful, where v is the old context
    ///
    /// Some(v) if a match was successful, v is new context
    fn matches<'a>(
        &self,
        context: MatchingContext<'a>,
    ) -> Result<MatchingContext<'a>, MatchingContext<'a>>;
}

impl Matcher for Class {
    fn matches<'a>(
        &self,
        context: MatchingContext<'a>,
    ) -> Result<MatchingContext<'a>, MatchingContext<'a>> {
        use Class::*;
        match self {
            Boundary => {
                match (
                    context.haystack_chars.current(),
                    context.haystack_chars.step().current(),
                ) {
                    (None, None) => Err(context),
                    (None, Some(c)) | (Some(c), None) => {
                        if Word.match_char(c) {
                            Ok(context)
                        } else {
                            Err(context)
                        }
                    }
                    (Some(c), Some(d)) => {
                        if (Word.match_char(c) && NWord.match_char(d))
                            || (NWord.match_char(c) && Word.match_char(d))
                        {
                            Ok(context)
                        } else {
                            Err(context)
                        }
                    }
                }
            }
            NBoundary => match Boundary.matches(context) {
                Ok(c) => Err(c),
                Err(c) => Ok(c),
            },
            _ => {
                let next = context.haystack_chars.step();
                match next.current() {
                    Some(c) if self.match_char(c) => Ok(MatchingContext {
                        haystack_chars: next,
                        matches: context.matches,
                    }),
                    _ => Err(context),
                }
            }
        }
    }
}

impl Matcher for Set {
    fn matches<'a>(
        &self,
        context: MatchingContext<'a>,
    ) -> Result<MatchingContext<'a>, MatchingContext<'a>> {
        let mut new_ctx = context.clone();
        for clss in self.characters.iter() {
            match clss.matches(new_ctx) {
                Ok(c) => {
                    if self.negated {
                        return Err(context);
                    } else {
                        return Ok(c);
                    }
                }
                Err(c) => new_ctx = c, // continue
            }
        }

        let next = context.haystack_chars.step();
        if let Some(c) = next.current() {
            for rnge in self.ranges.iter() {
                if rnge.0 <= c && c <= rnge.1 {
                    if self.negated {
                        return Err(context);
                    } else {
                        return Ok(MatchingContext {
                            haystack_chars: next,
                            matches: context.matches,
                        });
                    }
                }
            }

            // at this point, we are sure there is a character that has not matched anything in the set
            if self.negated {
                return Ok(MatchingContext {
                    haystack_chars: next,
                    matches: context.matches,
                });
            }
        }

        Err(context)
    }
}

impl Matcher for CharacterMatcher {
    fn matches<'a>(
        &self,
        context: MatchingContext<'a>,
    ) -> Result<MatchingContext<'a>, MatchingContext<'a>> {
        use CharacterMatcher::*;
        match self {
            Dot => {
                let next = context.haystack_chars.step();
                match next.current() {
                    Some(c) if c != '\n' => Ok(MatchingContext {
                        haystack_chars: next,
                        matches: context.matches,
                    }),
                    _ => Err(context),
                }
            }
            End => {
                if context.haystack_chars.step().current().is_none() {
                    Ok(context)
                } else {
                    Err(context)
                }
            }
            Beginning => match context.haystack_chars.current() {
                None => Ok(context),
                _ => Err(context),
            },
            Epsilon => Ok(context),
            BackRef(n) => {
                match context.get_match(*n as usize) {
                    GroupResult::None | GroupResult::Processing(_) => Ok(context), // We go the javascript way and treat it as epsilon
                    GroupResult::Done(m) => match context.haystack_chars.process(m) {
                        None => Err(context),
                        Some(new_chars) => Ok(MatchingContext {
                            haystack_chars: new_chars,
                            matches: context.matches,
                        }),
                    },
                }
            }
            MatchClass(clss) => clss.matches(context),
            MatchSet(set) => set.matches(context),
        }
    }
}

// This cannot be done by recursing though the AST due to backtracking :(
// Recursing through the string itself could work, but this regex has too many features for something like that
// impl Matcher for Regex {
//     fn matches<'a>(
//         &self,
//         context: MatchingContext<'a>,
//     ) -> Result<MatchingContext<'a>, MatchingContext<'a>> {
//         use Regex::*;
//         match self {
//             Matcher(char_matcher) => char_matcher.matches(context),
//             Group(id, inner_rgx) => {
//                 let old_str = context.haystack_chars.as_str();
//                 let mut new_ctx = inner_rgx.matches(context)?;
//                 new_ctx.set_match(
//                     *id as usize,
//                     old_str
//                         .strip_suffix(new_ctx.haystack_chars.as_str())
//                         .unwrap(),
//                 );
//                 Ok(new_ctx)
//             }
//             Sum(rgx_1, rgx_2) => rgx_1.matches(context).or_else(|c| rgx_2.matches(c)),
//             Cat(rgx_1, rgx_2) => {
//                 let new_ctx = rgx_1.matches(context.clone())?;
//                 // Maybe if rgx_2 does not match ... nvm
//                 rgx_2.matches(new_ctx).map_err(|_| context) // backtrack to old context
//             }
//             Star(inner_rgx) => {
//                 // greedily match
//                 // NEEDS FIXING
//                 // How can I backtrack??
//                 let mut new_ctx = context;
//                 loop {
//                     match inner_rgx.matches(new_ctx) {
//                         Ok(c) => new_ctx = c,
//                         Err(c) => {
//                             new_ctx = c;
//                             break;
//                         }
//                     }
//                 }
//                 Ok(new_ctx)
//             }
//         }
//     }
// }

#[cfg(test)]
mod test {
    use super::Matcher;
    use crate::{
        matcher::{GroupResult, MatchingContext},
        regex::{CharacterMatcher, Class, Set},
    };

    #[test]
    fn test_class_matcher() {
        let mut context = MatchingContext::new("1a_P :@");
        context = Class::Boundary.matches(context).unwrap();
        context = Class::Digit.matches(context).unwrap();
        context = Class::Word.matches(context).unwrap();
        context = Class::NBoundary.matches(context).unwrap();
        context = Class::Word.matches(context).unwrap();
        context = Class::Word.matches(context).unwrap();
        context = Class::Boundary.matches(context).unwrap();
        context = Class::Space.matches(context).unwrap();
        context = Class::NBoundary.matches(context).unwrap();
        context = Class::NDigit.matches(context).unwrap();
        context = Class::NSpace.matches(context).unwrap();
        Class::NBoundary.matches(context).unwrap();
    }

    #[test]
    fn test_set_matcher() {
        let context = MatchingContext::new("a");
        (Set {
            characters: vec![Class::Literal('a')],
            ranges: vec![],
            negated: false,
        })
        .matches(context.clone())
        .unwrap();

        (Set {
            characters: vec![Class::Word],
            ranges: vec![],
            negated: false,
        })
        .matches(context.clone())
        .unwrap();

        (Set {
            characters: vec![Class::Digit, Class::Space, Class::Boundary],
            ranges: vec![],
            negated: false,
        })
        .matches(context.clone())
        .unwrap();

        assert!((Set {
            characters: vec![Class::Digit, Class::Space],
            ranges: vec![],
            negated: false,
        })
        .matches(context.clone())
        .is_err());

        assert!((Set {
            characters: vec![Class::Digit, Class::Space],
            ranges: vec![('1', '9')],
            negated: false,
        })
        .matches(context.clone())
        .is_err());

        (Set {
            characters: vec![Class::Digit, Class::Space],
            ranges: vec![('a', 'a')],
            negated: false,
        })
        .matches(context.clone())
        .unwrap();

        assert!(Set {
            ranges: vec![],
            characters: vec![
                Class::Literal('a'),
                Class::Literal('b'),
                Class::Literal('c'),
            ],
            negated: true,
        }
        .matches(context.clone())
        .is_err());

        assert!(Set {
            ranges: vec![],
            characters: vec![
                Class::Literal('d'),
                Class::Literal('b'),
                Class::Literal('c'),
            ],
            negated: true,
        }
        .matches(context.clone())
        .is_ok());
    }

    #[test]
    fn test_character_matcher() {
        let mut context = MatchingContext::new("(\n B13");
        context.set_match(1, GroupResult::Done("B13"));

        assert!(CharacterMatcher::End.matches(context.clone()).is_err());

        context = CharacterMatcher::Beginning.matches(context).unwrap();
        context = CharacterMatcher::Dot.matches(context).unwrap(); // (

        assert!(CharacterMatcher::Dot.matches(context.clone()).is_err()); // . should not match newline

        context = CharacterMatcher::MatchSet(Set {
            characters: vec![Class::Digit, Class::Space, Class::Boundary],
            ranges: vec![],
            negated: false,
        })
        .matches(context)
        .unwrap(); // \n

        assert!(CharacterMatcher::BackRef(1)
            .matches(context.clone())
            .is_err());

        context = CharacterMatcher::Dot.matches(context).unwrap(); // but . should match other whitespace '\t'

        assert!(CharacterMatcher::Beginning
            .matches(context.clone())
            .is_err());

        context = CharacterMatcher::BackRef(1).matches(context).unwrap(); // B13
        CharacterMatcher::End.matches(context).unwrap();
    }
}
