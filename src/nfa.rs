use crate::regex::{CharacterMatcher, Regex};

struct Node {
    is_final: bool,
    outgoing: Vec<usize> // outgoing edges
}

struct Edge {
    from: usize, // pointer to nfa.nodes
    to: usize, // pointer to nfa.nodes
    matcher: CharacterMatcher // mixing with regex AST definition for less work
}

pub struct NFA {
    nodes: Vec<Node>, // nodes[0] is always the start node
    edges: Vec<Edge>
}

impl NFA {
    fn compile(regex: Regex) -> Self {
        todo!()
    }

    fn matches(haystack: &str) -> bool {
        todo!()
    }
}