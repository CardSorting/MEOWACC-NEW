// [LAYER: PLUMBING]
//! Pure, stateless O(1) intrusive-arena doubly-linked LRU cache with simultaneous
//! entry-count and byte-budget eviction, zero heap allocations on `get()`, and
//! built-in hit/miss/eviction telemetry (ported from dreambees-alpha).

use std::collections::HashMap;

struct LruNode<V> {
    key: String,
    value: V,
    bytes: usize,
    prev: Option<usize>,
    next: Option<usize>,
}

pub struct IntrusiveLru<V> {
    max_entries: usize,
    max_bytes: usize,
    nodes: Vec<Option<LruNode<V>>>,
    free_slots: Vec<usize>,
    index: HashMap<String, usize>,
    head: Option<usize>,
    tail: Option<usize>,
    total_bytes: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl<V> IntrusiveLru<V> {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes,
            nodes: Vec::new(),
            free_slots: Vec::new(),
            index: HashMap::new(),
            head: None,
            tail: None,
            total_bytes: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn record_miss(&mut self) {
        self.misses = self.misses.saturating_add(1);
    }

    pub fn get(&mut self, key: &str) -> Option<&V> {
        let Some(&slot) = self.index.get(key) else {
            self.misses = self.misses.saturating_add(1);
            return None;
        };
        self.move_to_front(slot);
        self.hits = self.hits.saturating_add(1);
        self.nodes[slot].as_ref().map(|n| &n.value)
    }

    pub fn peek(&self, key: &str) -> Option<&V> {
        let &slot = self.index.get(key)?;
        self.nodes[slot].as_ref().map(|n| &n.value)
    }

    pub fn insert(&mut self, key: String, value: V, bytes: usize) {
        if let Some(existing_slot) = self.index.remove(&key) {
            self.unlink_and_free(existing_slot);
        }
        if self.max_bytes == 0 || bytes > self.max_bytes {
            return;
        }

        while self.index.len() >= self.max_entries
            || self.total_bytes.saturating_add(bytes) > self.max_bytes
        {
            let Some(victim_slot) = self.tail else {
                break;
            };
            if let Some(victim) = self.unlink_and_free(victim_slot) {
                self.index.remove(&victim.key);
                self.evictions = self.evictions.saturating_add(1);
            }
        }

        let node = LruNode {
            key: key.clone(),
            value,
            bytes,
            prev: None,
            next: None,
        };
        let slot = if let Some(reused) = self.free_slots.pop() {
            self.nodes[reused] = Some(node);
            reused
        } else {
            let idx = self.nodes.len();
            self.nodes.push(Some(node));
            idx
        };

        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.index.insert(key, slot);
        self.push_front(slot);
    }

    pub fn remove(&mut self, key: &str) -> Option<V> {
        let slot = self.index.remove(key)?;
        self.unlink_and_free(slot).map(|n| n.value)
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free_slots.clear();
        self.index.clear();
        self.head = None;
        self.tail = None;
        self.total_bytes = 0;
    }

    fn push_front(&mut self, slot: usize) {
        let old_head = self.head;
        if let Some(node) = self.nodes[slot].as_mut() {
            node.prev = None;
            node.next = old_head;
        }
        if let Some(h) = old_head {
            if let Some(h_node) = self.nodes[h].as_mut() {
                h_node.prev = Some(slot);
            }
        } else {
            self.tail = Some(slot);
        }
        self.head = Some(slot);
    }

    fn move_to_front(&mut self, slot: usize) {
        if self.head == Some(slot) {
            return;
        }
        let (prev, next) = match self.nodes[slot].as_ref() {
            Some(n) => (n.prev, n.next),
            None => return,
        };
        if let Some(p) = prev {
            if let Some(p_node) = self.nodes[p].as_mut() {
                p_node.next = next;
            }
        }
        if let Some(nx) = next {
            if let Some(nx_node) = self.nodes[nx].as_mut() {
                nx_node.prev = prev;
            }
        } else {
            self.tail = prev;
        }
        self.push_front(slot);
    }

    fn unlink_and_free(&mut self, slot: usize) -> Option<LruNode<V>> {
        let node = self.nodes[slot].take()?;
        self.total_bytes = self.total_bytes.saturating_sub(node.bytes);

        match node.prev {
            Some(p) => {
                if let Some(p_node) = self.nodes[p].as_mut() {
                    p_node.next = node.next;
                }
            }
            None => {
                self.head = node.next;
            }
        }
        match node.next {
            Some(nx) => {
                if let Some(nx_node) = self.nodes[nx].as_mut() {
                    nx_node.prev = node.prev;
                }
            }
            None => {
                self.tail = node.prev;
            }
        }

        self.free_slots.push(slot);
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intrusive_lru_promotes_evicts_and_reuses_slots() {
        let mut lru = IntrusiveLru::new(3, 1024);
        lru.insert("a".to_string(), 1u32, 100);
        lru.insert("b".to_string(), 2u32, 100);
        lru.insert("c".to_string(), 3u32, 100);
        assert_eq!(lru.get("a"), Some(&1));
        lru.insert("d".to_string(), 4u32, 100);
        assert_eq!(lru.evictions(), 1);
        assert_eq!(lru.get("b"), None);
        assert_eq!(lru.get("a"), Some(&1));
    }
}
