use std::env;
use std::io::{self, BufRead, Write};
use std::num::IntErrorKind;
use std::process;
use trees::{AvlTree, RedBlackTree, SearchTree};

const USAGE: &str = "\
Usage: trees [avl | rb]

  avl    try the AVL tree
  rb     try the red-black tree
  (none) the program asks which tree you want

Example: cargo run --release -- rb
";

const HELP: &str = "\
Commands:
  insert <number> ...   add one or more numbers (duplicates are ignored)
  delete <number> ...   remove one or more numbers
  search <number> ...   is each number in the tree?
  print                 draw the tree
  inorder               list the numbers from smallest to largest
  height                height of the tree
  leaves                number of leaves
  empty                 is the tree empty?
  help                  show this list
  quit                  leave
Numbers must be whole numbers from -2147483648 to 2147483647.
";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() > 1 {
        eprintln!("error: expected at most one argument, got {}", args.len());
        eprint!("{USAGE}");
        process::exit(2);
    }

    let choice = match args.first() {
        Some(argument) if argument == "--help" || argument == "-h" => {
            print!("{USAGE}");
            return;
        }
        Some(argument) => argument.clone(),
        None => ask_which_tree(),
    };

    match tree_kind(&choice) {
        Some(TreeKind::Avl) => {
            println!("AVL tree. Type `help` to see the commands.");
            run(&mut AvlTree::<i32>::new());
        }
        Some(TreeKind::RedBlack) => {
            println!("Red-black tree. Type `help` to see the commands.");
            run(&mut RedBlackTree::<i32>::new());
        }
        None => {
            eprintln!("error: unknown tree `{choice}`. Use `avl` or `rb`.");
            eprint!("{USAGE}");
            process::exit(2);
        }
    }
}

enum TreeKind {
    Avl,
    RedBlack,
}

fn tree_kind(text: &str) -> Option<TreeKind> {
    match text.trim().to_lowercase().as_str() {
        "avl" | "1" => Some(TreeKind::Avl),
        "rb" | "red-black" | "redblack" | "2" => Some(TreeKind::RedBlack),
        _ => None,
    }
}

fn ask_which_tree() -> String {
    println!("Which tree do you want to try?");
    println!("  1) avl   (AVL tree)");
    println!("  2) rb    (red-black tree)");
    let stdin = io::stdin();
    loop {
        print!("Type avl or rb: ");
        let _ = io::stdout().flush();

        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => {
                eprintln!("\nerror: no tree was chosen");
                process::exit(2);
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: could not read input: {e}");
                process::exit(1);
            }
        }
        let answer = line.trim();
        if tree_kind(answer).is_some() {
            return answer.to_string();
        }
        if !answer.is_empty() {
            eprintln!("`{answer}` is not a tree. Type avl or rb.");
        }
    }
}

fn run(tree: &mut dyn SearchTree<i32>) {
    let stdin = io::stdin();
    loop {
        print!("> ");
        let _ = io::stdout().flush();

        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: could not read input: {e}");
                break;
            }
        }

        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        let command = first.to_lowercase();
        let arguments: Vec<&str> = words.collect();

        match command.as_str() {
            "insert" | "delete" | "search" => {
                let Some(keys) = numbers(&command, &arguments) else {
                    continue;
                };
                for key in keys {
                    match command.as_str() {
                        "insert" => {
                            if tree.insert(key) {
                                println!("inserted {key}");
                            } else {
                                println!("{key} is already in the tree, nothing added");
                            }
                        }
                        "delete" => {
                            if tree.delete(&key) {
                                println!("deleted {key}");
                            } else {
                                println!("{key} is not in the tree");
                            }
                        }
                        _ => {
                            let answer = if tree.contains(&key) {
                                "found"
                            } else {
                                "not found"
                            };
                            println!("{key}: {answer}");
                        }
                    }
                }
            }
            "print" | "inorder" | "height" | "leaves" | "empty" | "help" | "quit" | "exit"
                if !arguments.is_empty() =>
            {
                eprintln!("`{command}` does not take a number");
            }
            "print" => tree.print_tree(),
            "inorder" => tree.print_in_order(),
            "height" => println!("height: {}", tree.height()),
            "leaves" => println!("leaves: {}", tree.count_leaves()),
            "empty" => println!("{}", if tree.is_empty() { "yes, empty" } else { "no" }),
            "help" => print!("{HELP}"),
            "quit" | "exit" => break,
            other => eprintln!("unknown command `{other}`. Type `help` for the list."),
        }
    }
}

fn numbers(command: &str, arguments: &[&str]) -> Option<Vec<i32>> {
    if arguments.is_empty() {
        eprintln!("`{command}` needs a number, for example `{command} 5`");
        return None;
    }
    let mut keys = Vec::with_capacity(arguments.len());
    for text in arguments {
        match text.parse::<i32>() {
            Ok(n) => keys.push(n),
            Err(e) => {
                let reason = match e.kind() {
                    IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => {
                        "is out of range, numbers must be from -2147483648 to 2147483647"
                    }
                    _ => "is not a whole number",
                };
                eprintln!("`{text}` {reason}, nothing was changed");
                return None;
            }
        }
    }
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_numbers_are_read() {
        assert_eq!(numbers("insert", &["5", "-3", "+7"]), Some(vec![5, -3, 7]));
    }

    #[test]
    fn bad_numbers_change_nothing() {
        assert_eq!(numbers("insert", &[]), None);
        assert_eq!(numbers("insert", &["1", "abc"]), None);
        assert_eq!(numbers("insert", &["1.5"]), None);
        assert_eq!(numbers("insert", &["2147483648"]), None);
        assert_eq!(numbers("insert", &["-2147483649"]), None);
    }

    #[test]
    fn extreme_numbers_are_accepted() {
        assert_eq!(
            numbers("insert", &["-2147483648", "2147483647"]),
            Some(vec![i32::MIN, i32::MAX])
        );
    }

    #[test]
    fn tree_names() {
        assert!(matches!(tree_kind("AVL"), Some(TreeKind::Avl)));
        assert!(matches!(tree_kind(" rb "), Some(TreeKind::RedBlack)));
        assert!(matches!(tree_kind("2"), Some(TreeKind::RedBlack)));
        assert!(tree_kind("").is_none());
        assert!(tree_kind("bst").is_none());
    }

    #[test]
    fn both_trees_handle_extreme_keys() {
        let trees: [Box<dyn SearchTree<i32>>; 2] =
            [Box::new(AvlTree::new()), Box::new(RedBlackTree::new())];
        for mut tree in trees {
            for k in [0, i32::MAX, i32::MIN, -1, 1, i32::MAX - 1, i32::MIN + 1] {
                assert!(tree.insert(k));
            }
            assert!(!tree.insert(i32::MIN));
            assert_eq!(
                tree.in_order(),
                vec![i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX]
            );
            assert!(tree.delete(&i32::MAX));
            assert!(tree.delete(&i32::MIN));
            assert!(!tree.contains(&i32::MAX));
            assert_eq!(tree.in_order(), vec![i32::MIN + 1, -1, 0, 1, i32::MAX - 1]);
        }
    }
}
