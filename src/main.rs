use std::env;
use std::fs;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::process;
use std::str::FromStr;

use nfa::NFA;
use regex::Regex;

mod matcher;
mod nfa;
mod regex;

fn to_nfa(pattern: &str) -> NFA {
    let regex = Regex::from_str(pattern).unwrap();
    NFA::compile(regex)
}

fn match_pattern(input_line: &str, pattern: &str) -> bool {
    let nfa = to_nfa(pattern);
    nfa.matches(input_line)
}

fn main() {
    let mut args = env::args().skip(1);

    if args.next().unwrap() != "-E" {
        println!("Expected first argument to be '-E'");
        process::exit(1);
    }

    let pattern = args.next().expect("pattern after -E");

    let found = match args.next() {
        None => input_loop(&pattern),
        Some(file_name) => match_file(&pattern, &file_name),
    };

    process::exit(if found { 0 } else { 1 })
}

fn input_loop(pattern: &str) -> bool {
    let mut input_line = String::new();
    io::stdin().read_line(&mut input_line).unwrap();

    match_pattern(&input_line, pattern)
}

fn match_file(pattern: &str, file_name: &str) -> bool {
    let nfa = to_nfa(pattern);

    let reader = BufReader::new(fs::File::open(file_name).expect("existing file"));

    let mut found = false;
    for line in reader.lines().map_while(Result::ok) {
        if nfa.matches(&line) {
            found = true;
            println!("{line}")
        }
    }

    found
}
