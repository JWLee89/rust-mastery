//! b09 fixed. Moving `self.head` out through `&mut self` would leave `*self` partially moved, and
//! the caller still owns `*self` (E0507). `Option::take` is `mem::replace(&mut self.head, None)`:
//! it moves the old value out and leaves a valid `None` in its place, in one step.

pub struct Stack {
    head: Option<Box<Node>>,
}

struct Node {
    elem: i32,
    next: Option<Box<Node>>,
}

impl Stack {
    pub fn new() -> Self {
        Stack { head: None }
    }

    pub fn push(&mut self, elem: i32) {
        let node = Box::new(Node { elem, next: self.head.take() });
        self.head = Some(node);
    }

    pub fn peek(&self) -> Option<i32> {
        self.head.as_ref().map(|n| n.elem)
    }

    pub fn second(&self) -> Option<i32> {
        self.head.as_ref()?.next.as_ref().map(|n| n.elem)
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let mut s = super::Stack::new();
        s.push(1);
        s.push(2);
        assert_eq!(s.peek(), Some(2));
        assert_eq!(s.second(), Some(1));
    }
}
