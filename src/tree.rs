use std::fmt::Display;

pub trait SearchTree<T: Display> {
    fn insert(&mut self, key: T) -> bool;

    fn delete(&mut self, key: &T) -> bool;

    fn contains(&self, key: &T) -> bool;

    fn count_leaves(&self) -> usize;

    fn height(&self) -> usize;

    fn is_empty(&self) -> bool;

    fn in_order(&self) -> Vec<T>;

    fn render(&self) -> String;

    fn print_in_order(&self) {
        let keys: Vec<String> = self.in_order().iter().map(|k| k.to_string()).collect();
        if keys.is_empty() {
            println!("(empty tree)");
        } else {
            println!("{}", keys.join(" "));
        }
    }

    fn print_tree(&self) {
        print!("{}", self.render());
    }
}
