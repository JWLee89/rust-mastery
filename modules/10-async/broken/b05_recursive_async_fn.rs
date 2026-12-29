// Make it compile: recursively sum a tree, asynchronously.
// Run: rustc --edition 2024 --crate-type lib broken/b05_recursive_async_fn.rs
// Expected error: E0733 (recursion in an async fn requires boxing)
// Goal: fix it by boxing the recursive call. Then explain, in terms of the state-machine enum,
// why the unboxed version would have infinite size.

pub struct Node {
    pub value: u64,
    pub children: Vec<Node>,
}

pub async fn sum(node: &Node) -> u64 {
    let mut total = node.value;
    for child in &node.children {
        total += sum(child).await;
    }
    total
}
