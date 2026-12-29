//! b17 fixed. In the original, `&mut cur.next` is created on every iteration; on the iteration
//! where it is `None`, we return `cur`, but NLL already decided the borrow (which flows into
//! `cur`, which flows into the return) must last until the end of the function. Polonius
//! accepts the original.
//!
//! Fix: decide with a short shared borrow (`is_some()`), and create the long `&mut` borrow only
//! on the path that moves the cursor.

pub struct Node {
    pub val: i32,
    pub next: Option<Box<Node>>,
}

pub fn last_mut(head: &mut Node) -> &mut Node {
    let mut cur = head;
    while cur.next.is_some() {
        cur = cur.next.as_mut().unwrap();
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let mut list = Node {
            val: 1,
            next: Some(Box::new(Node { val: 2, next: None })),
        };
        last_mut(&mut list).val = 20;
        assert_eq!(list.next.as_ref().unwrap().val, 20);
    }
}
