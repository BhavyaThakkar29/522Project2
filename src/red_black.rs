//! The red-black tree.
//!
//! A red-black tree is a binary search tree whose nodes are colored red or
//! black, following five rules:
//!
//! 1. The root is black.
//! 2. Every other node is red or black.
//! 3. All leaves (the empty spots at the bottom) count as black.
//! 4. A red node can only have black children.
//! 5. Every path from the root down to a leaf has the same number of black nodes.
//!
//! Rules 4 and 5 stop either side from getting much longer than the other, so
//! the height stays within 2 * log2(n + 1) and every operation is O(log n).
//!
//! How it works:
//! * A new node is inserted like in any binary search tree and colored red.
//!   That can only break rule 4 (a red node under a red node), and
//!   `insert_fixup` repairs it by recoloring and rotating, moving up the tree.
//! * Deleting a black node removes one black node from a path, which breaks
//!   rule 5. `delete_fixup` repairs it the same way.
//!
//! The left and right cases of the repairs are mirror images. Instead of
//! writing everything twice, the code works with a `Side` and its `opposite`.

use crate::node::{self, Link, Node, NodeColor, NodeRef};
use crate::tree::SearchTree;
use std::cmp::Ordering;
use std::fmt::Display;
use std::rc::Rc;
use std::rc::Weak;

pub struct RedBlackTree<T> {
    root: Link<T>,
}

/// Left or right, so one piece of code can handle both mirror-image cases.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

// ---------------------------------------------------------------- helpers

fn parent_of<T>(n: &NodeRef<T>) -> Link<T> {
    n.borrow().parent.upgrade()
}

fn child<T>(n: &NodeRef<T>, side: Side) -> Link<T> {
    let b = n.borrow();
    match side {
        Side::Left => b.left.clone(),
        Side::Right => b.right.clone(),
    }
}

/// Which child of `parent` is `n`?
fn side_of<T>(parent: &NodeRef<T>, n: &NodeRef<T>) -> Side {
    let is_left = parent
        .borrow()
        .left
        .as_ref()
        .is_some_and(|left| Rc::ptr_eq(left, n));
    if is_left {
        Side::Left
    } else {
        Side::Right
    }
}

/// Like `side_of`, but `x` may be an empty spot. An empty spot is on the left
/// if the parent's left slot is empty. (This is only used when the other
/// child exists, so the answer is never ambiguous.)
fn side_of_link<T>(parent: &NodeRef<T>, x: &Link<T>) -> Side {
    match x {
        Some(n) => side_of(parent, n),
        None => {
            if parent.borrow().left.is_none() {
                Side::Left
            } else {
                Side::Right
            }
        }
    }
}

fn color_of<T>(n: &NodeRef<T>) -> NodeColor {
    n.borrow().color.clone()
}

fn set_color<T>(n: &NodeRef<T>, color: NodeColor) {
    n.borrow_mut().color = color;
}

fn is_red_node<T>(n: &NodeRef<T>) -> bool {
    n.borrow().color == NodeColor::Red
}

/// Rule 3: an empty spot counts as black.
fn is_red<T>(link: &Link<T>) -> bool {
    link.as_ref().is_some_and(is_red_node)
}

/// The node with the smallest key in the subtree that starts at `n`.
fn leftmost<T>(n: &NodeRef<T>) -> NodeRef<T> {
    let mut current = Rc::clone(n);
    loop {
        let next = current.borrow().left.clone();
        match next {
            Some(left) => current = left,
            None => return current,
        }
    }
}

// -------------------------------------------------------- tree operations

impl<T> RedBlackTree<T> {
    pub fn new() -> Self {
        RedBlackTree { root: None }
    }

    /// Install a new root. The root has no parent.
    fn set_root(&mut self, root: Link<T>) {
        if let Some(r) = &root {
            r.borrow_mut().parent = Weak::new();
        }
        self.root = root;
    }

    /// Rotate around `n`. `Side::Left` is a left rotation (its right child
    /// moves up), `Side::Right` is a right rotation. The rotation itself is
    /// shared with the AVL tree (`node::rotate_left` / `rotate_right`); here
    /// we also hook the new top node into the tree above.
    fn rotate(&mut self, n: &NodeRef<T>, dir: Side) {
        let above = parent_of(n).map(|p| {
            let side = side_of(&p, n);
            (p, side)
        });
        let top = match dir {
            Side::Left => node::rotate_left(Rc::clone(n)),
            Side::Right => node::rotate_right(Rc::clone(n)),
        };
        match above {
            Some((p, Side::Left)) => node::set_left(&p, Some(top)),
            Some((p, Side::Right)) => node::set_right(&p, Some(top)),
            None => self.set_root(Some(top)),
        }
    }

    /// Put the subtree `v` where the subtree `u` was (in `u`'s parent).
    fn transplant(&mut self, u: &NodeRef<T>, v: Link<T>) {
        match parent_of(u) {
            None => self.set_root(v),
            Some(p) => match side_of(&p, u) {
                Side::Left => node::set_left(&p, v),
                Side::Right => node::set_right(&p, v),
            },
        }
    }

    /// Repair the tree after inserting the red node `z`. The only rule that
    /// can be broken is rule 4 (red node with a red parent).
    fn insert_fixup(&mut self, mut z: NodeRef<T>) {
        loop {
            // A node without a parent is the root: nothing to repair.
            let Some(parent) = parent_of(&z) else { break };
            // A black parent cannot break rule 4: done.
            if !is_red_node(&parent) {
                break;
            }
            // The root is black, so a red parent always has a parent.
            let Some(grand) = parent_of(&parent) else { break };
            let side = side_of(&grand, &parent);

            match child(&grand, side.opposite()) {
                // Red uncle: recolor, then continue from the grandparent.
                Some(uncle) if is_red_node(&uncle) => {
                    set_color(&parent, NodeColor::Black);
                    set_color(&uncle, NodeColor::Black);
                    set_color(&grand, NodeColor::Red);
                    z = grand;
                }
                // Black (or empty) uncle: one or two rotations finish the job.
                _ => {
                    let mut lower = parent;
                    if side_of(&lower, &z) == side.opposite() {
                        // `z` is on the inside (a zig-zag): rotate it outward first.
                        self.rotate(&lower, side);
                        lower = z.clone();
                    }
                    set_color(&lower, NodeColor::Black);
                    set_color(&grand, NodeColor::Red);
                    self.rotate(&grand, side.opposite());
                    break;
                }
            }
        }

        // Rule 1.
        if let Some(root) = &self.root {
            set_color(root, NodeColor::Black);
        }
    }

    /// Repair the tree after a black node was removed. `x` is the node that
    /// took its place (it may be an empty spot) and `x_parent` is its parent.
    /// `x` carries an "extra black". The loop moves the extra black up the
    /// tree, or gets rid of it with rotations.
    fn delete_fixup(&mut self, mut x: Link<T>, mut x_parent: Link<T>) {
        // `x_parent` is empty when `x` is the root.
        while let Some(parent) = x_parent.clone() {
            // A red `x` simply becomes black below.
            if is_red(&x) {
                break;
            }

            let side = side_of_link(&parent, &x);
            // A node with an extra black always has a sibling (rule 5).
            let mut sibling = child(&parent, side.opposite())
                .expect("a node with an extra black always has a sibling");

            // Case 1: red sibling. Rotate so the sibling becomes black.
            if is_red_node(&sibling) {
                set_color(&sibling, NodeColor::Black);
                set_color(&parent, NodeColor::Red);
                self.rotate(&parent, side);
                sibling = child(&parent, side.opposite())
                    .expect("a node with an extra black always has a sibling");
            }

            let near = child(&sibling, side);
            let far = child(&sibling, side.opposite());

            // Case 2: black sibling with two black children. Push the extra
            // black up to the parent.
            if !is_red(&near) && !is_red(&far) {
                set_color(&sibling, NodeColor::Red);
                x = Some(Rc::clone(&parent));
                x_parent = parent_of(&parent);
                continue;
            }

            // Case 3: the far child is black, so the near child is red.
            // Rotate so the red child ends up on the far side.
            let far = if is_red(&far) {
                far
            } else {
                let near = near.expect("the near child is red");
                set_color(&near, NodeColor::Black);
                set_color(&sibling, NodeColor::Red);
                self.rotate(&sibling, side.opposite());
                sibling = child(&parent, side.opposite())
                    .expect("a node with an extra black always has a sibling");
                child(&sibling, side.opposite())
            };

            // Case 4: the far child is red. One rotation removes the extra black.
            set_color(&sibling, color_of(&parent));
            set_color(&parent, NodeColor::Black);
            if let Some(far) = far {
                set_color(&far, NodeColor::Black);
            }
            self.rotate(&parent, side);
            x = self.root.clone();
            break;
        }

        if let Some(x) = x {
            set_color(&x, NodeColor::Black);
        }
    }
}

impl<T> Default for RedBlackTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------- the trait

impl<T: Ord + Copy + Display> SearchTree<T> for RedBlackTree<T> {
    fn insert(&mut self, key: T) -> bool {
        // Walk down like an ordinary binary search tree to find the empty spot.
        let mut parent: Link<T> = None;
        let mut side = Side::Left;
        let mut current = self.root.clone();
        while let Some(node) = current {
            let order = key.cmp(&node.borrow().key);
            current = match order {
                Ordering::Equal => return false, // duplicate: add nothing
                Ordering::Less => {
                    side = Side::Left;
                    node.borrow().left.clone()
                }
                Ordering::Greater => {
                    side = Side::Right;
                    node.borrow().right.clone()
                }
            };
            parent = Some(node);
        }

        // New nodes are red (`Node::new_ref` does that).
        let new_node = Node::new_ref(key);
        match &parent {
            None => self.set_root(Some(Rc::clone(&new_node))),
            Some(p) => match side {
                Side::Left => node::set_left(p, Some(Rc::clone(&new_node))),
                Side::Right => node::set_right(p, Some(Rc::clone(&new_node))),
            },
        }
        self.insert_fixup(new_node);
        true
    }

    fn delete(&mut self, key: &T) -> bool {
        let Some(z) = node::find(&self.root, key) else {
            return false;
        };
        let z_left = child(&z, Side::Left);
        let z_right = child(&z, Side::Right);

        // `removed_color`: the color of the node that leaves its place.
        // `x`: the node (maybe an empty spot) that moves into that place.
        // `x_parent`: the parent of `x` after the move.
        let removed_color;
        let x;
        let x_parent;

        match (z_left, z_right) {
            // No left child: the right child (or nothing) takes z's place.
            (None, right) => {
                removed_color = color_of(&z);
                x = right.clone();
                x_parent = parent_of(&z);
                self.transplant(&z, right);
            }
            // No right child: the left child takes z's place.
            (left @ Some(_), None) => {
                removed_color = color_of(&z);
                x = left.clone();
                x_parent = parent_of(&z);
                self.transplant(&z, left);
            }
            // Two children: the next larger node `y` (the leftmost node on
            // the right) takes z's place and z's color.
            (Some(left), Some(right)) => {
                let y = leftmost(&right);
                removed_color = color_of(&y);
                x = child(&y, Side::Right);
                if Rc::ptr_eq(&y, &right) {
                    x_parent = Some(Rc::clone(&y));
                } else {
                    x_parent = parent_of(&y);
                    self.transplant(&y, x.clone());
                    node::set_right(&y, Some(Rc::clone(&right)));
                }
                self.transplant(&z, Some(Rc::clone(&y)));
                node::set_left(&y, Some(left));
                set_color(&y, color_of(&z));
            }
        }

        // Removing a red node breaks no rule. Removing a black one breaks rule 5.
        if removed_color == NodeColor::Black {
            self.delete_fixup(x, x_parent);
        }
        if let Some(root) = &self.root {
            set_color(root, NodeColor::Black);
        }
        true
    }

    fn contains(&self, key: &T) -> bool {
        node::contains(&self.root, key)
    }

    fn count_leaves(&self) -> usize {
        node::count_leaves(&self.root)
    }

    /// Counted by walking the tree (this tree does not store heights).
    fn height(&self) -> usize {
        node::height(&self.root)
    }

    fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    fn in_order(&self) -> Vec<T> {
        node::in_order(&self.root)
    }

    fn render(&self) -> String {
        node::render(&self.root, &|n| {
            let color = match n.color {
                NodeColor::Red => "red",
                NodeColor::Black => "black",
            };
            format!("{} ({color})", n.key)
        })
    }
}

// ----------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeSet;

    /// Check every red-black rule for the subtree at `link`. Returns the
    /// number of black nodes on every path down (rule 5), or `None` if
    /// anything is wrong:
    /// * keys are in binary-search-tree order (between `lo` and `hi`)
    /// * each parent pointer points at the real parent
    /// * a red node has no red child (rule 4)
    /// * both sides have the same number of black nodes (rule 5)
    ///
    /// An empty spot is a black leaf (rule 3) and counts as one black node.
    fn check<T: Ord + Copy>(
        link: &Link<T>,
        parent: &Weak<RefCell<Node<T>>>,
        lo: Option<T>,
        hi: Option<T>,
    ) -> Option<usize> {
        let Some(n) = link else { return Some(1) };
        let b = n.borrow();
        if lo.is_some_and(|lo| b.key <= lo) || hi.is_some_and(|hi| b.key >= hi) {
            return None;
        }
        if !Weak::ptr_eq(&b.parent, parent) {
            return None;
        }
        if b.color == NodeColor::Red && (is_red(&b.left) || is_red(&b.right)) {
            return None;
        }
        let me = Rc::downgrade(n);
        let left = check(&b.left, &me, lo, Some(b.key))?;
        let right = check(&b.right, &me, Some(b.key), hi)?;
        if left != right {
            return None;
        }
        Some(left + usize::from(b.color == NodeColor::Black))
    }

    fn assert_valid(tree: &RedBlackTree<i32>) {
        // Rule 1.
        let root_is_black = match &tree.root {
            None => true,
            Some(r) => !is_red_node(r),
        };
        assert!(root_is_black, "root is red:\n{}", tree.render());
        assert!(
            check(&tree.root, &Weak::new(), None, None).is_some(),
            "red-black rules broken:\n{}",
            tree.render()
        );
    }

    /// Small repeatable pseudo-random numbers (no extra crate needed).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, below: u64) -> i32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) % below) as i32
        }
    }

    fn tree_of(keys: &[i32]) -> RedBlackTree<i32> {
        let mut tree = RedBlackTree::new();
        for &k in keys {
            tree.insert(k);
        }
        tree
    }

    #[test]
    fn empty_tree() {
        let tree: RedBlackTree<i32> = RedBlackTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 0);
        assert_eq!(tree.count_leaves(), 0);
        assert_eq!(tree.in_order(), Vec::<i32>::new());
        assert_eq!(tree.render(), "(empty tree)\n");
        assert!(!tree.contains(&1));
    }

    #[test]
    fn root_is_black_and_new_nodes_are_red() {
        let tree = tree_of(&[10]);
        assert_eq!(tree.render(), "10 (black)\n");
        let tree = tree_of(&[10, 5]);
        assert_eq!(tree.render(), "10 (black)\n└── L: 5 (red)\n");
    }

    #[test]
    fn duplicates_add_nothing() {
        let mut tree = tree_of(&[5, 3, 8]);
        assert!(!tree.insert(5));
        assert!(!tree.insert(3));
        assert_eq!(tree.in_order(), vec![3, 5, 8]);
        assert_valid(&tree);
    }

    #[test]
    fn red_uncle_is_fixed_by_recoloring() {
        // 1 goes under the red 5, whose sibling 15 is red: recolor only.
        let tree = tree_of(&[10, 5, 15, 1]);
        let expected = "10 (black)\n\
                        ├── L: 5 (black)\n\
                        │   └── L: 1 (red)\n\
                        └── R: 15 (black)\n";
        assert_eq!(tree.render(), expected);
    }

    #[test]
    fn straight_and_zigzag_cases_are_fixed_by_rotations() {
        let expected = "20 (black)\n├── L: 10 (red)\n└── R: 30 (red)\n";
        // right-right, left-left, left-right, right-left
        for keys in [[10, 20, 30], [30, 20, 10], [30, 10, 20], [10, 30, 20]] {
            let tree = tree_of(&keys);
            assert_valid(&tree);
            assert_eq!(tree.render(), expected, "inserting {keys:?}");
        }
    }

    #[test]
    fn ascending_inserts_stay_balanced() {
        // A plain binary search tree would become a 1000-long chain here.
        let mut tree = RedBlackTree::new();
        for k in 1..=1000 {
            tree.insert(k);
        }
        assert_valid(&tree);
        assert_eq!(tree.in_order(), (1..=1000).collect::<Vec<_>>());
        // Red-black bound: height <= 2 * log2(n + 1), which is about 20 here.
        assert!(tree.height() <= 20, "height was {}", tree.height());
    }

    #[test]
    fn descending_inserts_stay_balanced() {
        let mut tree = RedBlackTree::new();
        for k in (1..=1000).rev() {
            tree.insert(k);
        }
        assert_valid(&tree);
        assert!(tree.height() <= 20);
    }

    #[test]
    fn height_and_leaves() {
        // 2 is the black root, 1 and 3 are black, 4 is red under 3.
        let tree = tree_of(&[2, 1, 3, 4]);
        assert_valid(&tree);
        assert_eq!(tree.in_order(), vec![1, 2, 3, 4]);
        assert_eq!(tree.height(), 3);
        assert_eq!(tree.count_leaves(), 2); // 1 and 4
    }

    #[test]
    fn contains_finds_only_present_keys() {
        let tree = tree_of(&[10, 20, 30, 40, 50]);
        for k in [10, 20, 30, 40, 50] {
            assert!(tree.contains(&k));
        }
        for k in [0, 15, 55] {
            assert!(!tree.contains(&k));
        }
    }

    #[test]
    fn delete_every_kind_of_node() {
        let mut tree = tree_of(&[50, 30, 70, 20, 40, 60, 80, 10, 35, 45, 65]);
        assert_valid(&tree);
        for key in [10, 20, 30, 50, 65, 40, 70] {
            assert!(tree.delete(&key), "deleting {key}");
            assert_valid(&tree);
            assert!(!tree.contains(&key));
        }
        assert_eq!(tree.in_order(), vec![35, 45, 60, 80]);
        assert!(!tree.delete(&999)); // not in the tree
        assert_eq!(tree.in_order(), vec![35, 45, 60, 80]);
    }

    #[test]
    fn delete_everything_in_three_different_orders() {
        let keys: Vec<i32> = (1..=200).collect();

        let mut tree = tree_of(&keys);
        for &k in &keys {
            assert!(tree.delete(&k));
            assert_valid(&tree);
        }
        assert!(tree.is_empty());
        assert_eq!(tree.height(), 0);

        let mut tree = tree_of(&keys);
        for &k in keys.iter().rev() {
            assert!(tree.delete(&k));
            assert_valid(&tree);
        }
        assert!(tree.is_empty());

        // A shuffled order (Fisher-Yates with the small generator).
        let mut shuffled = keys.clone();
        let mut rng = Lcg(7);
        for i in (1..shuffled.len()).rev() {
            let j = rng.next(i as u64 + 1) as usize;
            shuffled.swap(i, j);
        }
        let mut tree = tree_of(&keys);
        for &k in &shuffled {
            assert!(tree.delete(&k));
            assert_valid(&tree);
        }
        assert!(tree.is_empty());
    }

    #[test]
    fn random_operations_match_a_standard_set() {
        for (seed, range) in [(42, 150), (1234, 40), (99, 1000)] {
            let mut rng = Lcg(seed);
            let mut tree = RedBlackTree::new();
            let mut reference = BTreeSet::new();
            for step in 0..6000 {
                let key = rng.next(range);
                if rng.next(2) == 0 {
                    assert_eq!(tree.delete(&key), reference.remove(&key), "step {step}");
                } else {
                    assert_eq!(tree.insert(key), reference.insert(key), "step {step}");
                }
                assert_valid(&tree);
                assert_eq!(tree.in_order(), reference.iter().copied().collect::<Vec<_>>());
                assert_eq!(tree.is_empty(), reference.is_empty());
            }
        }
    }

    #[test]
    fn no_reference_cycles_so_memory_is_freed() {
        let tree = tree_of(&(1..=100).collect::<Vec<_>>());
        let root = Rc::downgrade(tree.root.as_ref().unwrap());
        assert!(root.upgrade().is_some());
        drop(tree);
        assert!(root.upgrade().is_none(), "the nodes were not freed");
    }

    #[test]
    fn deleted_nodes_are_freed_too() {
        let mut tree = tree_of(&[10, 5, 15, 3, 7]);
        let node_5 = Rc::downgrade(&node::find(&tree.root, &5).unwrap());
        assert!(tree.delete(&5));
        assert!(node_5.upgrade().is_none(), "the deleted node is still alive");
    }
}
