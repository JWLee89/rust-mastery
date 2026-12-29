//! b05 — E0733: recursion in an async fn requires boxing.
//!
//! **Why it fails:** the future of `sum` is an enum whose "suspended at `sum(child).await`"
//! variant must *contain* the child's future, which is again a `sum` future, which contains
//! another... The type would have infinite size, exactly like `enum List { Cons(i32, List) }`.
//!
//! **Fix:** put the recursive future behind a pointer: `Box::pin(sum(child)).await`. Each level
//! of recursion now costs one heap allocation, and the outer future has a finite size. (Since
//! Rust 1.77 this is all you need; before that you had to write a non-async `fn` returning
//! `Pin<Box<dyn Future>>`.)

pub struct Node {
    pub value: u64,
    pub children: Vec<Node>,
}

pub async fn sum(node: &Node) -> u64 {
    let mut total = node.value;
    for child in &node.children {
        total += Box::pin(sum(child)).await;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_tree() {
        let leaf = |v| Node { value: v, children: vec![] };
        let tree = Node {
            value: 1,
            children: vec![leaf(2), Node { value: 3, children: vec![leaf(4)] }],
        };
        assert_eq!(super::super::drive(sum(&tree)), 10);
    }
}
