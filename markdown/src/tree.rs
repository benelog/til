//! Trees of nodes that are numbered, so that no walk over one needs recursion.

use crate::util::NONE;

#[derive(Clone, Copy)]
struct Links {
    parent: usize,
    first: usize,
    last: usize,
    prev: usize,
    next: usize,
    count: usize,
}

/// The shape of a forest: each node's parent, siblings and children. What a node holds is kept by its number
/// elsewhere.
pub struct Forest {
    links: Vec<Links>,
}

impl Forest {
    pub fn new() -> Forest {
        Forest { links: Vec::new() }
    }

    /// Adds a node that is in no tree yet.
    pub fn add(&mut self) -> usize {
        self.links.push(Links { parent: NONE, first: NONE, last: NONE, prev: NONE, next: NONE, count: 0 });
        self.links.len() - 1
    }

    pub fn parent(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.parent,
            None => NONE,
        }
    }

    pub fn first(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.first,
            None => NONE,
        }
    }

    pub fn last(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.last,
            None => NONE,
        }
    }

    pub fn prev(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.prev,
            None => NONE,
        }
    }

    pub fn next(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.next,
            None => NONE,
        }
    }

    /// How many children goldmark counts for `n`, which is one more than it has after some insertions.
    pub fn count(&self, n: usize) -> usize {
        match self.links.get(n) {
            Some(l) => l.count,
            None => 0,
        }
    }

    fn set_parent(&mut self, n: usize, v: usize) {
        if let Some(l) = self.links.get_mut(n) {
            l.parent = v;
        }
    }

    fn set_first(&mut self, n: usize, v: usize) {
        if let Some(l) = self.links.get_mut(n) {
            l.first = v;
        }
    }

    fn set_last(&mut self, n: usize, v: usize) {
        if let Some(l) = self.links.get_mut(n) {
            l.last = v;
        }
    }

    fn set_prev(&mut self, n: usize, v: usize) {
        if let Some(l) = self.links.get_mut(n) {
            l.prev = v;
        }
    }

    fn set_next(&mut self, n: usize, v: usize) {
        if let Some(l) = self.links.get_mut(n) {
            l.next = v;
        }
    }

    fn add_count(&mut self, n: usize, up: bool) {
        if let Some(l) = self.links.get_mut(n) {
            if up {
                l.count += 1;
            } else {
                l.count = l.count.saturating_sub(1);
            }
        }
    }

    /// Takes `v` out of `parent`, if it is a child of it.
    pub fn remove(&mut self, parent: usize, v: usize) {
        if v == NONE || parent == NONE || self.parent(v) != parent {
            return;
        }
        self.add_count(parent, false);
        let prev = self.prev(v);
        let next = self.next(v);
        if prev != NONE {
            self.set_next(prev, next);
        } else {
            self.set_first(parent, next);
        }
        if next != NONE {
            self.set_prev(next, prev);
        } else {
            self.set_last(parent, prev);
        }
        self.set_parent(v, NONE);
        self.set_prev(v, NONE);
        self.set_next(v, NONE);
    }

    /// Takes `v` out of the tree that it is in.
    pub fn detach(&mut self, v: usize) {
        let parent = self.parent(v);
        if parent != NONE {
            self.remove(parent, v);
        }
    }

    /// Makes `v` the last child of `parent`.
    pub fn append(&mut self, parent: usize, v: usize) {
        if v == NONE || parent == NONE || v == parent {
            return;
        }
        self.detach(v);
        let last = self.last(parent);
        if self.first(parent) == NONE {
            self.set_first(parent, v);
            self.set_next(v, NONE);
            self.set_prev(v, NONE);
        } else {
            self.set_next(last, v);
            self.set_prev(v, last);
        }
        self.set_parent(v, parent);
        self.set_last(parent, v);
        self.add_count(parent, true);
    }

    /// Puts `v` before `at`, a child of `parent`, or last if `at` is `NONE`.
    pub fn insert_before(&mut self, parent: usize, at: usize, v: usize) {
        if v == NONE || parent == NONE || v == parent || v == at {
            return;
        }
        self.add_count(parent, true);
        if at == NONE {
            self.append(parent, v);
            return;
        }
        self.detach(v);
        if self.parent(at) == parent {
            let prev = self.prev(at);
            if prev != NONE {
                self.set_next(prev, v);
                self.set_prev(v, prev);
            } else {
                self.set_first(parent, v);
                self.set_prev(v, NONE);
            }
            self.set_next(v, at);
            self.set_prev(at, v);
            self.set_parent(v, parent);
        }
    }

    /// Puts `v` after `at`, a child of `parent`.
    pub fn insert_after(&mut self, parent: usize, at: usize, v: usize) {
        let next = self.next(at);
        self.insert_before(parent, next, v);
    }

    /// Puts `v` where `old` is, and takes `old` out.
    pub fn replace(&mut self, parent: usize, old: usize, v: usize) {
        self.insert_before(parent, old, v);
        self.remove(parent, old);
    }

    /// The node after `n` in a walk of the tree under `root` that visits a node before its children; `NONE` at
    /// the end. With `skip`, the children of `n` are left out.
    pub fn after(&self, root: usize, n: usize, skip: bool) -> usize {
        if !skip {
            let first = self.first(n);
            if first != NONE {
                return first;
            }
        }
        let mut cur = n;
        loop {
            if cur == root || cur == NONE {
                return NONE;
            }
            let next = self.next(cur);
            if next != NONE {
                return next;
            }
            cur = self.parent(cur);
        }
    }
}
