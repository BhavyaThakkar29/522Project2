use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt::Display;
use std::rc::{Rc, Weak};

pub type NodeRef<T> = Rc<RefCell<Node<T>>>;

pub type Link<T> = Option<NodeRef<T>>;

#[derive(Clone, Debug, PartialEq)]
pub enum NodeColor {
    Red,
    Black,
}

pub struct Node<T> {
    pub color: NodeColor,
    pub key: T,
    pub height: usize,
    pub parent: Weak<RefCell<Node<T>>>,
    pub left: Link<T>,
    pub right: Link<T>,
}

impl<T> Node<T> {
    pub fn new_ref(key: T) -> NodeRef<T> {
        Rc::new(RefCell::new(Node {
            color: NodeColor::Red,
            key,
            height: 1,
            parent: Weak::new(),
            left: None,
            right: None,
        }))
    }
}

pub fn set_left<T>(parent: &NodeRef<T>, child: Link<T>) {
    if let Some(c) = &child {
        c.borrow_mut().parent = Rc::downgrade(parent);
    }
    parent.borrow_mut().left = child;
}

pub fn set_right<T>(parent: &NodeRef<T>, child: Link<T>) {
    if let Some(c) = &child {
        c.borrow_mut().parent = Rc::downgrade(parent);
    }
    parent.borrow_mut().right = child;
}

pub fn rotate_right<T>(y: NodeRef<T>) -> NodeRef<T> {
    let left = y.borrow_mut().left.take();
    let Some(x) = left else {
        return y;
    };
    let b = x.borrow_mut().right.take();
    set_left(&y, b);
    set_right(&x, Some(y));
    x
}

pub fn rotate_left<T>(x: NodeRef<T>) -> NodeRef<T> {
    let right = x.borrow_mut().right.take();
    let Some(y) = right else {
        return x;
    };
    let b = y.borrow_mut().left.take();
    set_right(&x, b);
    set_left(&y, Some(x));
    y
}

pub fn find<T: Ord>(root: &Link<T>, key: &T) -> Link<T> {
    let mut current = root.clone();
    while let Some(node) = current {
        let order = key.cmp(&node.borrow().key);
        current = match order {
            Ordering::Equal => return Some(node),
            Ordering::Less => node.borrow().left.clone(),
            Ordering::Greater => node.borrow().right.clone(),
        };
    }
    None
}

pub fn contains<T: Ord>(root: &Link<T>, key: &T) -> bool {
    find(root, key).is_some()
}

pub fn min_key<T: Copy>(root: &NodeRef<T>) -> T {
    let mut current = Rc::clone(root);
    loop {
        let next = current.borrow().left.clone();
        match next {
            Some(left) => current = left,
            None => {
                let key = current.borrow().key;
                return key;
            }
        }
    }
}

pub fn height<T>(root: &Link<T>) -> usize {
    match root {
        None => 0,
        Some(node) => {
            let n = node.borrow();
            1 + height(&n.left).max(height(&n.right))
        }
    }
}

pub fn count_leaves<T>(root: &Link<T>) -> usize {
    match root {
        None => 0,
        Some(node) => {
            let n = node.borrow();
            if n.left.is_none() && n.right.is_none() {
                1
            } else {
                count_leaves(&n.left) + count_leaves(&n.right)
            }
        }
    }
}

pub fn in_order<T: Copy>(root: &Link<T>) -> Vec<T> {
    fn walk<T: Copy>(link: &Link<T>, out: &mut Vec<T>) {
        if let Some(node) = link {
            let n = node.borrow();
            walk(&n.left, out);
            out.push(n.key);
            walk(&n.right, out);
        }
    }
    let mut keys = Vec::new();
    walk(root, &mut keys);
    keys
}

pub fn render<T: Display>(root: &Link<T>, label: &dyn Fn(&Node<T>) -> String) -> String {
    match root {
        None => "(empty tree)\n".to_string(),
        Some(node) => {
            let mut out = String::new();
            out += &label(&node.borrow());
            out.push('\n');
            let (left, right) = children(node);
            render_children(&left, &right, "", label, &mut out);
            out
        }
    }
}

fn children<T>(node: &NodeRef<T>) -> (Link<T>, Link<T>) {
    let n = node.borrow();
    (n.left.clone(), n.right.clone())
}

fn render_children<T: Display>(
    left: &Link<T>,
    right: &Link<T>,
    prefix: &str,
    label: &dyn Fn(&Node<T>) -> String,
    out: &mut String,
) {
    let kids: Vec<(&str, &NodeRef<T>)> = [("L", left), ("R", right)]
        .into_iter()
        .filter_map(|(side, link)| link.as_ref().map(|node| (side, node)))
        .collect();

    for (i, (side, node)) in kids.iter().enumerate() {
        let is_last = i + 1 == kids.len();
        let branch = if is_last { "└── " } else { "├── " };
        *out += &format!("{prefix}{branch}{side}: {}\n", label(&node.borrow()));

        let child_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
        let (l, r) = children(node);
        render_children(&l, &r, &child_prefix, label, out);
    }
}
