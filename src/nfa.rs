use std::collections::HashSet;

use crate::{
    matcher::{CharsImm, GroupResult, Matcher, MatchingContext},
    regex::{CharacterMatcher, Regex},
};

struct Node {
    is_final: bool,
    outgoing: Vec<EdgeIdx>, // outgoing edges
    begin_groups: HashSet<u32>,
    end_groups: HashSet<u32>,
}

#[derive(Debug)]
struct Edge {
    to: NodeIdx,               // pointer to nfa.nodes
    matcher: CharacterMatcher, // mixing with regex AST definition for less work
}

pub struct Nfa {
    nodes: Vec<Node>, // nodes[0] is always the start node
    edges: Vec<Edge>,
}

type NodeIdx = usize;
type EdgeIdx = usize;

impl Nfa {
    fn initialize() -> Self {
        let mut new = Self {
            nodes: vec![],
            edges: vec![],
        };
        new.new_node(false);
        new.new_node(true);
        new
    }

    fn get_node(&self, idx: NodeIdx) -> &Node {
        &self.nodes[idx]
    }

    fn get_edge(&self, idx: EdgeIdx) -> &Edge {
        &self.edges[idx]
    }

    // Fortunately we do not need to remove edges/nodes...
    fn new_node(&mut self, is_final: bool) -> NodeIdx {
        self.nodes.push(Node {
            is_final,
            outgoing: vec![],
            begin_groups: HashSet::new(),
            end_groups: HashSet::new(),
        });
        self.nodes.len() - 1
    }

    fn connect(&mut self, from: NodeIdx, to: NodeIdx, matcher: CharacterMatcher) {
        self.edges.push(Edge { to, matcher });
        self.nodes[from].outgoing.push(self.edges.len() - 1);
    }

    fn insert_regex(&mut self, regex: Regex, from: NodeIdx, to: NodeIdx) {
        // https://julesjacobs.com/notes/nfa/nfa.pdf
        match regex {
            Regex::Matcher(matcher) => self.connect(from, to, matcher),
            Regex::Cat(r1, r2) => {
                let mid = self.new_node(false);
                self.insert_regex(*r1, from, mid);
                self.insert_regex(*r2, mid, to);
            }
            Regex::Group(idx, rgx) => {
                self.nodes[from].begin_groups.insert(idx);
                self.insert_regex(*rgx, from, to);
                self.nodes[to].end_groups.insert(idx);
            }
            Regex::Sum(r1, r2) => {
                self.insert_regex(*r1, from, to);
                self.insert_regex(*r2, from, to);
            }
            Regex::Star(rgx) => {
                let mid = self.new_node(false);
                self.insert_regex(Regex::Matcher(CharacterMatcher::Epsilon), from, mid);
                self.insert_regex(*rgx, mid, mid);
                self.insert_regex(Regex::Matcher(CharacterMatcher::Epsilon), mid, to);
            }
        }
    }

    pub fn compile(regex: Regex) -> Self {
        let mut fresh = Nfa::initialize();
        fresh.insert_regex(regex, 0, 1);
        fresh
    }

    pub fn match_start_w_chars<'a>(&self, chars: CharsImm<'a>) -> Option<(&'a str, &'a str)> {
        let start_view = chars.as_str();
        let mut stack: Vec<DFSContext<'a>> = vec![DFSContext {
            matching_context: MatchingContext {
                haystack_chars: chars,
                matches: vec![],
            },
            node_idx: 0, // start node
        }];

        // DFS on the nfa
        // TODO: worry about epsilon and no-progress loops later
        while let Some(context) = stack.pop() {
            let mut new_match_ctx = context.matching_context.clone();
            let node = self.get_node(context.node_idx);

            if node.is_final {
                let end_view = new_match_ctx.haystack_chars.as_str();

                // safety: start and end view point to the same string
                let offset = unsafe { end_view.as_ptr().offset_from(start_view.as_ptr()) };

                return Some((&start_view[..(offset as usize)], end_view));
            }

            for begin_id in node.begin_groups.iter() {
                new_match_ctx.set_match(
                    *begin_id as usize,
                    GroupResult::Processing(new_match_ctx.haystack_chars.as_str()),
                );
            }

            for end_id in node.end_groups.iter() {
                match new_match_ctx.get_match(*end_id as usize) {
                    GroupResult::None => unreachable!(
                        "Group ID {end_id} has not even been entered in yet! {:?}",
                        new_match_ctx.clone()
                    ),
                    GroupResult::Done(_) => {
                        // The group is wrapped inside a quantifier allowing multiple matches
                        // we simply keep the first match and ignore
                    }
                    GroupResult::Processing(full) => {
                        new_match_ctx.set_match(
                            *end_id as usize,
                            GroupResult::Done(
                                full.strip_suffix(new_match_ctx.haystack_chars.as_str())
                                    .unwrap(),
                            ),
                        );
                    }
                }
            }

            // reverse for greedy matching on *
            for edge_idx in node.outgoing.iter().rev() {
                let edge = self.get_edge(*edge_idx);
                if let Ok(ctx) = edge.matcher.matches(new_match_ctx.clone()) {
                    stack.push(DFSContext {
                        matching_context: ctx,
                        node_idx: edge.to,
                    });
                }
            }
        }

        None
    }

    #[cfg(test)]
    fn matches_from_start(&self, haystack: &str) -> bool {
        self.match_start_w_chars(CharsImm::new(haystack)).is_some()
    }

    // wrapping the regex r in '.*r' and running `matches_from_start` would also work
    // but then you have to worry about respecting ^, so no
    pub fn matches(&self, haystack: &str) -> bool {
        let mut chars = CharsImm::new(haystack);

        while !chars.finished {
            if self.match_start_w_chars(chars.clone()).is_some() {
                return true;
            }
            chars = chars.step();
        }

        false
    }

    fn walk_matches<'a, F>(&self, haystack: &'a str, mut f: F)
    where
        F: FnMut(Walk<'a>),
    {
        let mut chars = CharsImm::new(haystack);

        while !chars.finished {
            if let Some((find, rest)) = self.match_start_w_chars(chars.clone()) {
                f(Walk::Match(find));
                chars = CharsImm::new(rest);
            } else {
                chars = chars.step();
                if let Some(c) = chars.current() {
                    f(Walk::Char(c));
                }
            }
        }
    }

    pub fn all_matches<'a>(&self, haystack: &'a str) -> Vec<&'a str> {
        let mut matches = Vec::new();

        self.walk_matches(haystack, |w| {
            if let Walk::Match(m) = w {
                matches.push(m);
            }
        });

        matches
    }

    pub fn highlighted_matches(&self, haystack: &str) -> Option<String> {
        let mut s = String::new();
        let mut match_count = 0;

        self.walk_matches(haystack, |w| match w {
            Walk::Match(m) => {
                s.push_str("\x1b[1;31m");
                s.push_str(m);
                s.push_str("\x1b[0m");
                match_count += 1;
            }
            Walk::Char(c) => s.push(c),
        });

        (match_count != 0).then(|| s)
    }
}

enum Walk<'a> {
    Match(&'a str),
    Char(char),
}

struct DFSContext<'a> {
    matching_context: MatchingContext<'a>,
    node_idx: NodeIdx,
}

#[cfg(test)]
mod test {
    use std::str::FromStr;

    use crate::{nfa::Nfa, regex::Regex};

    #[test]
    fn test_basic_match() {
        let regex = Regex::from_str("abc").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_basic_no_match() {
        let regex = Regex::from_str("def").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_start_anchor() {
        let regex = Regex::from_str("^abc").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_end_anchor() {
        let regex = Regex::from_str("abcd$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_start_and_end_anchor() {
        let regex = Regex::from_str("^abcd$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_character_class_word() {
        let regex = Regex::from_str("\\w\\w\\w").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abc123"));
    }

    #[test]
    fn test_character_class_digit() {
        let regex = Regex::from_str("\\d\\d\\d").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("123abc"));
    }

    #[test]
    fn test_character_class_mixed() {
        let regex = Regex::from_str("\\w\\d\\w").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("a1b2c3"));
    }

    #[test]
    fn test_wildcard() {
        let regex = Regex::from_str("a.c").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_wildcard_no_match() {
        let regex = Regex::from_str("a.d").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start("abcd"));
    }

    #[test]
    fn test_groups() {
        let regex = Regex::from_str("(ab)*").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abab"));

        let regex = Regex::from_str("(abc(abc)+)abc\\1").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches("abcabcabcabcabc"));
        assert!(!nfa.matches("abcabcabcabc"));
    }

    #[test]
    fn test_backreference() {
        let regex = Regex::from_str("(ab)\\1").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abab"));
    }

    #[test]
    fn test_backreference_no_match() {
        let regex = Regex::from_str("(ab)\\1").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start("abba"));
    }

    #[test]
    fn test_alternation_match() {
        let regex = Regex::from_str("dog|cat").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("cat"));
    }

    #[test]
    fn test_alternation_no_match() {
        let regex = Regex::from_str("dog|cat").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start("bird"));
    }

    #[test]
    fn test_star_quantifier() {
        let regex = Regex::from_str("a*").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("aaa"));
    }

    #[test]
    fn test_set_match() {
        let regex = Regex::from_str("[abc]").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("a"));
    }

    #[test]
    fn test_set_no_match() {
        let regex = Regex::from_str("[abc]").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start("d"));
    }

    #[test]
    fn test_empty_string() {
        let regex = Regex::from_str("abc").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(!nfa.matches_from_start(""));
    }

    #[test]
    fn test_full_match() {
        let regex = Regex::from_str("abc").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abc"));
    }

    #[test]
    fn test_complex_regex_1() {
        let regex = Regex::from_str("(123|abc)[123xyz]*").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abc123xyz"));
    }

    #[test]
    fn test_complex_regex_2() {
        let regex = Regex::from_str("a(\\w\\d)*").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("a1b2c3"));
    }

    #[test]
    fn test_complex_regex_3() {
        let regex = Regex::from_str("^((abc|def|ghi)x)*$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcxdefxghix"));
    }

    #[test]
    fn test_complex_regex_4() {
        let regex = Regex::from_str("aa(b|c)*d").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("aabccd"));
    }

    #[test]
    fn test_complex_regex_5() {
        let regex = Regex::from_str("(\\w\\d)*xyz").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("a1b2c3xyz"));
    }

    #[test]
    fn test_complex_regex_6() {
        let regex = Regex::from_str("^((aa|bb|cc)*)$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("aabbcc"));
    }

    #[test]
    fn test_complex_regex_7() {
        let regex = Regex::from_str("\\d\\d([-])\\d\\d\\1\\d\\d").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("12-34-56"));
    }

    #[test]
    fn test_complex_regex_8() {
        let regex = Regex::from_str("([a-d]*\\d*|[w-z]*)[a-z][a-z]*").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcd1234wxyz"));
    }

    #[test]
    fn test_complex_regex_9() {
        let regex = Regex::from_str("^\\d\\d\\d(xyz|abc)(abc|xyz)$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("123abcxyz"));
    }

    #[test]
    fn test_complex_regex_10() {
        let regex = Regex::from_str("^([a-z]*)\\1$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("abcdabcd"));
    }

    #[test]
    fn test_complex_regex_11() {
        let regex = Regex::from_str("('(cat) and \\2') is the same as \\1").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches_from_start("'cat and cat' is the same as 'cat and cat'"));
    }

    #[test]
    fn test_neg_set() {
        let regex = Regex::from_str("[^abc]").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches("dog"));
        assert!(!nfa.matches("cab"));
    }

    #[test]
    fn test_anchor_start() {
        let regex = Regex::from_str("^log").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches("log"));
        assert!(!nfa.matches("slog"));
    }

    #[test]
    fn test_anchor_end() {
        let regex = Regex::from_str("dog$").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches("heyo dog"));
        assert!(!nfa.matches("hello doggo"));
    }

    // #[test]
    // fn test_large_regex() {
    //     let regex = dbg!(Regex::from_str("^(([a-z!][a-z!][a-z!][a-z!]?|\\d\\d\\d\\d\\d?|\\w\\w+)([-_.]?))*$")).unwrap();
    //     let nfa = NFA::compile(regex);
    //     assert!(nfa.matches("file!.file-name.123"));
    // }

    #[test]
    fn test_zero_or_one() {
        let regex = Regex::from_str("once a (drea+mer), alwaysz? a").unwrap();
        let nfa = Nfa::compile(regex);
        assert!(nfa.matches("once a dreaaamer, always a"));
        assert!(nfa.matches("once a dreaaamer, alwaysz a"));
        assert!(!nfa.matches("once a dreaaamer, alwayszzz a"));
    }
}
