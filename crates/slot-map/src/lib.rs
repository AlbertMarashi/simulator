//! A slot map: a contiguous data structure with stable keys.
//!
//! Values are stored in a dense `Vec<T>` for cache-friendly iteration.
//! Each value is addressed by a `Key` that remains valid across
//! insertions and deletions of other elements. Deletion uses swap-remove
//! internally, so iteration order is not guaranteed.
//!
//! # Examples
//! ```
//! use slot_map::SlotMap;
//!
//! let mut sm = SlotMap::new();
//! let key = sm.insert("hello");
//! assert_eq!(sm.get(key), Some(&"hello"));
//! ```

/// A stable handle into a `SlotMap`.
///
/// Contains an index into the slot table and a generation counter.
/// The generation detects use-after-free: if a key's generation doesn't
/// match its slot's current generation, the key is stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    index: u32,
    generation: u32,
}

/// A dense-storage container with stable keys and O(1) insert/remove/access.
#[derive(Clone)]
pub struct SlotMap<T> {
    /// Contiguous value storage — swap-removed on deletion.
    data: Vec<T>,
    /// Parallel to `data`: maps each data position back to its slot index.
    erase: Vec<u32>,
    /// Indexed by `Key::index`. Maps stable keys to data positions.
    slots: Vec<Slot>,
    /// Head of the free-slot linked list (index into `slots`), or `u32::MAX` if empty.
    free_head: u32,
}

/// Internal slot: either alive (pointing to a data index) or free (pointing to
/// the next free slot).
#[derive(Clone, Copy)]
struct Slot {
    /// If alive: index into `data`. If free: index of next free slot (or `u32::MAX`).
    value: u32,
    /// Incremented on each reuse. Matched against `Key::generation`.
    generation: u32,
    /// Whether this slot currently holds a live value.
    alive: bool,
}

impl<T> SlotMap<T> {
    /// Creates an empty slot map.
    pub fn new() -> Self {
        SlotMap {
            data: Vec::new(),
            erase: Vec::new(),
            slots: Vec::new(),
            free_head: u32::MAX,
        }
    }

    /// Inserts a value and returns a stable key.
    pub fn insert(&mut self, value: T) -> Key {
        let data_index = self.data.len() as u32;
        self.data.push(value);

        let slot_index = if self.free_head != u32::MAX {
            // Reuse a free slot
            let idx = self.free_head;
            let slot = &mut self.slots[idx as usize];
            self.free_head = slot.value; // next in free list
            slot.value = data_index;
            slot.alive = true;
            idx
        } else {
            // Allocate a new slot
            let idx = self.slots.len() as u32;
            self.slots.push(Slot {
                value: data_index,
                generation: 0,
                alive: true,
            });
            idx
        };

        self.erase.push(slot_index);

        Key {
            index: slot_index,
            generation: self.slots[slot_index as usize].generation,
        }
    }

    /// Removes and returns the value associated with a key,
    /// or `None` if the key is stale or invalid.
    ///
    /// After removal, the key becomes stale — subsequent `get` calls
    /// with this key will return `None`. The slot is recycled for
    /// future insertions with an incremented generation.
    ///
    /// # Examples
    /// ```
    /// use slot_map::SlotMap;
    ///
    /// let mut sm = SlotMap::new();
    /// let key = sm.insert(42);
    /// assert_eq!(sm.remove(key), Some(42));
    /// assert_eq!(sm.get(key), None);
    /// ```
    pub fn remove(&mut self, key: Key) -> Option<T> {
        let slot = self.slots.get(key.index as usize)?;
        if !slot.alive || slot.generation != key.generation {
            return None;
        }
        let data_index = slot.value as usize;

        // Swap-remove from dense storage
        let value = self.data.swap_remove(data_index);
        self.erase.swap_remove(data_index);

        // If swap_remove moved the last element into data_index,
        // update that element's slot to point to the new position.
        if data_index < self.data.len() {
            let moved_slot_index = self.erase[data_index];
            self.slots[moved_slot_index as usize].value = data_index as u32;
        }

        // Mark slot as free and push onto free list
        let slot = &mut self.slots[key.index as usize];
        slot.alive = false;
        slot.generation += 1;
        slot.value = self.free_head;
        self.free_head = key.index;

        Some(value)
    }

    /// Returns a reference to the value associated with a key,
    /// or `None` if the key is stale or invalid.
    pub fn get(&self, key: Key) -> Option<&T> {
        let slot = self.slots.get(key.index as usize)?;
        if !slot.alive || slot.generation != key.generation {
            return None;
        }
        Some(&self.data[slot.value as usize])
    }

    /// Returns a mutable reference to the value associated with a key,
    /// or `None` if the key is stale or invalid.
    pub fn get_mut(&mut self, key: Key) -> Option<&mut T> {
        let slot = self.slots.get(key.index as usize)?;
        if !slot.alive || slot.generation != key.generation {
            return None;
        }
        Some(&mut self.data[slot.value as usize])
    }

    /// Returns the number of live values in the slot map.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the slot map contains no live values.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the dense storage index for a key, or `None` if stale.
    ///
    /// The dense index is the position of the value in the contiguous
    /// `data` array. This is useful for building parallel arrays
    /// (e.g. per-node accumulators) that align with iteration order.
    ///
    /// # Note
    /// Dense indices are invalidated by any `insert` or `remove` operation.
    pub fn dense_index(&self, key: Key) -> Option<usize> {
        let slot = self.slots.get(key.index as usize)?;
        if !slot.alive || slot.generation != key.generation {
            return None;
        }
        Some(slot.value as usize)
    }

    /// Returns `true` if the key refers to a live value.
    pub fn contains(&self, key: Key) -> bool {
        self.slots
            .get(key.index as usize)
            .is_some_and(|s| s.alive && s.generation == key.generation)
    }

    /// Iterates over all live `(Key, &T)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Key, &T)> {
        self.data.iter().enumerate().map(|(data_idx, value)| {
            let slot_index = self.erase[data_idx];
            let slot = &self.slots[slot_index as usize];
            let key = Key {
                index: slot_index,
                generation: slot.generation,
            };
            (key, value)
        })
    }

    /// Iterates over all live `(Key, &mut T)` pairs.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Key, &mut T)> {
        let erase = &self.erase;
        let slots = &self.slots;
        self.data.iter_mut().enumerate().map(move |(data_idx, value)| {
            let slot_index = erase[data_idx];
            let slot = &slots[slot_index as usize];
            let key = Key {
                index: slot_index,
                generation: slot.generation,
            };
            (key, value)
        })
    }

    /// Iterates over all live keys.
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.iter().map(|(key, _)| key)
    }
}

impl<T> Default for SlotMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_get() {
        let mut sm = SlotMap::new();
        let key = sm.insert(42);
        assert_eq!(sm.get(key), Some(&42));
    }

    #[test]
    fn remove_returns_value() {
        let mut sm = SlotMap::new();
        let key = sm.insert(42);
        assert_eq!(sm.remove(key), Some(42));
    }

    #[test]
    fn removed_key_is_stale() {
        let mut sm = SlotMap::new();
        let key = sm.insert(42);
        sm.remove(key);
        assert_eq!(sm.get(key), None);
    }

    #[test]
    fn remove_nonexistent_returns_none() {
        let mut sm = SlotMap::<i32>::new();
        let key = Key { index: 99, generation: 0 };
        assert_eq!(sm.remove(key), None);
    }

    #[test]
    fn slot_reuse_after_remove() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert("a");
        sm.remove(k1);
        let k2 = sm.insert("b");
        // Reuses the same slot index but with bumped generation
        assert_eq!(k2.index, k1.index);
        assert_eq!(k2.generation, k1.generation + 1);
        assert_eq!(sm.get(k2), Some(&"b"));
        // Old key is still stale
        assert_eq!(sm.get(k1), None);
    }

    #[test]
    fn remove_middle_preserves_others() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert(10);
        let k2 = sm.insert(20);
        let k3 = sm.insert(30);
        sm.remove(k2);
        assert_eq!(sm.get(k1), Some(&10));
        assert_eq!(sm.get(k2), None);
        assert_eq!(sm.get(k3), Some(&30));
    }

    #[test]
    fn get_mut_modifies_value() {
        let mut sm = SlotMap::new();
        let key = sm.insert(1);
        *sm.get_mut(key).unwrap() = 99;
        assert_eq!(sm.get(key), Some(&99));
    }

    #[test]
    fn len_and_is_empty() {
        let mut sm = SlotMap::new();
        assert!(sm.is_empty());
        assert_eq!(sm.len(), 0);
        let k1 = sm.insert("x");
        assert_eq!(sm.len(), 1);
        sm.insert("y");
        assert_eq!(sm.len(), 2);
        sm.remove(k1);
        assert_eq!(sm.len(), 1);
        assert!(!sm.is_empty());
    }

    #[test]
    fn contains_key() {
        let mut sm = SlotMap::new();
        let key = sm.insert(1);
        assert!(sm.contains(key));
        sm.remove(key);
        assert!(!sm.contains(key));
    }

    #[test]
    fn iter_visits_all_live_values() {
        let mut sm = SlotMap::new();
        sm.insert(10);
        sm.insert(20);
        sm.insert(30);
        let mut values: Vec<_> = sm.iter().map(|(_, v)| *v).collect();
        values.sort();
        assert_eq!(values, vec![10, 20, 30]);
    }

    #[test]
    fn iter_skips_removed() {
        let mut sm = SlotMap::new();
        sm.insert(10);
        let k2 = sm.insert(20);
        sm.insert(30);
        sm.remove(k2);
        let mut values: Vec<_> = sm.iter().map(|(_, v)| *v).collect();
        values.sort();
        assert_eq!(values, vec![10, 30]);
    }

    #[test]
    fn iter_mut_modifies_values() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert(1);
        let k2 = sm.insert(2);
        for (_, v) in sm.iter_mut() {
            *v *= 10;
        }
        assert_eq!(sm.get(k1), Some(&10));
        assert_eq!(sm.get(k2), Some(&20));
    }

    #[test]
    fn keys_returns_valid_keys() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert("a");
        let k2 = sm.insert("b");
        let keys: Vec<_> = sm.keys().collect();
        assert!(keys.contains(&k1));
        assert!(keys.contains(&k2));
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn double_remove_returns_none() {
        let mut sm = SlotMap::new();
        let key = sm.insert(42);
        assert_eq!(sm.remove(key), Some(42));
        assert_eq!(sm.remove(key), None);
    }

    #[test]
    fn stress_insert_remove_cycle() {
        let mut sm = SlotMap::new();
        let mut keys = Vec::new();
        // Insert 100 items
        for i in 0..100 {
            keys.push(sm.insert(i));
        }
        assert_eq!(sm.len(), 100);
        // Remove every other item
        for i in (0..100).step_by(2) {
            sm.remove(keys[i]);
        }
        assert_eq!(sm.len(), 50);
        // Reinsert 50 — should reuse freed slots
        for i in 0..50 {
            sm.insert(1000 + i);
        }
        assert_eq!(sm.len(), 100);
        // All odd keys still valid
        for i in (1..100).step_by(2) {
            assert_eq!(sm.get(keys[i]), Some(&i));
        }
        // All even keys stale
        for i in (0..100).step_by(2) {
            assert_eq!(sm.get(keys[i]), None);
        }
    }

    #[test]
    fn dense_index_tracks_position() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert(10);
        let k2 = sm.insert(20);
        let k3 = sm.insert(30);

        let i1 = sm.dense_index(k1).unwrap();
        let i2 = sm.dense_index(k2).unwrap();
        let i3 = sm.dense_index(k3).unwrap();

        // All indices are distinct and within range
        assert!(i1 < 3 && i2 < 3 && i3 < 3);
        assert_ne!(i1, i2);
        assert_ne!(i2, i3);
    }

    #[test]
    fn dense_index_updates_after_remove() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert(10);
        let k2 = sm.insert(20);
        let k3 = sm.insert(30);

        sm.remove(k1);

        // k1 stale → None
        assert_eq!(sm.dense_index(k1), None);
        // k2, k3 still valid and within new len
        let i2 = sm.dense_index(k2).unwrap();
        let i3 = sm.dense_index(k3).unwrap();
        assert!(i2 < 2 && i3 < 2);
        assert_ne!(i2, i3);
    }

    #[test]
    fn clone_is_independent() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert(42);
        let mut sm2 = sm.clone();

        *sm2.get_mut(k1).unwrap() = 99;
        assert_eq!(sm.get(k1), Some(&42));
        assert_eq!(sm2.get(k1), Some(&99));
    }

    #[test]
    fn insert_multiple_get_each() {
        let mut sm = SlotMap::new();
        let k1 = sm.insert("a");
        let k2 = sm.insert("b");
        let k3 = sm.insert("c");
        assert_eq!(sm.get(k1), Some(&"a"));
        assert_eq!(sm.get(k2), Some(&"b"));
        assert_eq!(sm.get(k3), Some(&"c"));
    }
}
