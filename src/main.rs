use std::env;
use std::fs;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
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
    let mut args = env::args().skip(1).peekable();

    // flags do not determine any unique functionality in this challenge
    while args.next_if(|arg| arg.starts_with('-')).is_some() {}

    let pattern = args.next().expect("pattern is necessary");

    let found = match args.next() {
        None => input_loop(&pattern),
        Some(file_name) => {
            if fs::metadata(&file_name).expect("does not exist").is_file() {
                // may be multiple
                let mut multiple = false;
                let mut found = false;

                for rest in args {
                    multiple = true;
                    found |= match_file(&pattern, Path::new(&rest), true);
                }
                found | match_file(&pattern, Path::new(&file_name), multiple)
            } else {
                // directory
                match_dir(&pattern, Path::new(&file_name))
            }
        }
    };

    process::exit(if found { 0 } else { 1 })
}

fn input_loop(pattern: &str) -> bool {
    let mut input_line = String::new();
    io::stdin().read_line(&mut input_line).unwrap();

    match_pattern(&input_line, pattern)
}

fn match_file(pattern: &str, file: &Path, include_prefix: bool) -> bool {
    let nfa = to_nfa(pattern);

    let reader = BufReader::new(fs::File::open(file).expect("existing file"));

    let mut found = false;
    for line in reader.lines().map_while(Result::ok) {
        if nfa.matches(&line) {
            found = true;
            if include_prefix {
                println!("{}:{line}", file.display())
            } else {
                println!("{line}")
            }
        }
    }

    found
}

fn match_dir(pattern: &str, dir: &Path) -> bool {
    let mut found = false;
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            found |= match_dir(pattern, &path);
        } else {
            found |= match_file(pattern, &path, true);
        }
    }
    found
}
