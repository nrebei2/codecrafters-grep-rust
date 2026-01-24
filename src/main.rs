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

fn main() {
    let mut args = env::args().skip(1).peekable();

    let mut only_matching = false;

    // flags do not determine any unique functionality in this challenge
    while let Some(flag) = args.next_if(|arg| arg.starts_with('-')) {
        if flag == "-o" {
            only_matching = true;
        } else if let Some((_, _val)) = flag.split_once("--color=") {
            todo!()
        }
    }

    let pattern = args.next().expect("pattern is necessary");

    let found = match args.next() {
        None => input_loop(&pattern, only_matching),
        Some(file_name) => {
            if fs::metadata(&file_name).expect("does not exist").is_file() {
                // may be multiple
                let mut multiple = false;
                let mut found = false;

                for rest in args {
                    multiple = true;
                    found |= match_file(&pattern, Path::new(&rest), true, only_matching);
                }
                found | match_file(&pattern, Path::new(&file_name), multiple, only_matching)
            } else {
                // directory
                match_dir(&pattern, Path::new(&file_name), only_matching)
            }
        }
    };

    process::exit(if found { 0 } else { 1 })
}

fn input_loop(pattern: &str, only_matching: bool) -> bool {
    match_lines(
        pattern,
        io::stdin().lines().map_while(Result::ok),
        None,
        only_matching,
    )
}

fn match_lines<T: AsRef<str>, I: Iterator<Item = T>>(
    pattern: &str,
    lines: I,
    prefix: Option<String>,
    only_matching: bool,
) -> bool {
    let nfa = to_nfa(pattern);

    let mut found = false;
    for line in lines {
        let line = line.as_ref();
        if only_matching {
            for find in nfa.all_matches(line) {
                found = true;
                if let Some(prefix) = &prefix {
                    println!("{}:{find}", prefix)
                } else {
                    println!("{find}")
                }
            }
        } else if nfa.matches(line) {
            found = true;
            if let Some(prefix) = &prefix {
                println!("{}:{line}", prefix)
            } else {
                println!("{line}")
            }
        }
    }

    found
}

fn match_file(pattern: &str, file: &Path, include_prefix: bool, only_matching: bool) -> bool {
    let reader = BufReader::new(fs::File::open(file).expect("existing file"));
    match_lines(
        pattern,
        reader.lines().map_while(Result::ok),
        Some(file.display().to_string()),
        only_matching,
    )
}

fn match_dir(pattern: &str, dir: &Path, only_matching: bool) -> bool {
    let mut found = false;
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            found |= match_dir(pattern, &path, only_matching);
        } else {
            found |= match_file(pattern, &path, true, only_matching);
        }
    }
    found
}
