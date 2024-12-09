use crate::regex::{CharacterMatcher, Regex};

struct Node {
    is_final: bool,
    outgoing: Vec<EdgeIdx> // outgoing edges
}

struct Edge {
    to: NodeIdx, // pointer to nfa.nodes
    matcher: CharacterMatcher // mixing with regex AST definition for less work
}

pub struct NFA {
    nodes: Vec<Node>, // nodes[0] is always the start node
    edges: Vec<Edge>
}

type NodeIdx = usize;
type EdgeIdx = usize;

impl NFA {
    fn initialize() -> Self {
        let mut new = Self { nodes: vec![], edges: vec![] };
        new.new_node(false);
        new.new_node(true);
        new
    }

    // Fortunately we do not need to remove edges/nodes...
    fn new_node(&mut self, is_final: bool) -> NodeIdx {
        self.nodes.push(Node {is_final, outgoing: vec![]});
        self.nodes.len() - 1
    }

    fn connect(&mut self, from: NodeIdx, to: NodeIdx, matcher: CharacterMatcher) {
        
    }

    fn insert_regex(&mut self, regex: Regex, from: NodeIdx, to: NodeIdx) {

    }

    fn compile(regex: Regex) -> Self {
        let mut fresh = NFA::initialize();
        fresh.insert_regex(regex, 0, 1);
        fresh
    }

    fn matches(haystack: &str) -> bool {
        todo!()
    }
}