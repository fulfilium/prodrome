use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The crate's one causal order: each key comes after the keys of `rests_on`
/// that it rests on, and unrelated keys come in key order.
///
/// The order does not depend on the order of the input. The walk ignores an
/// edge to a key that `rests_on` does not hold. `Err` holds the least key that
/// a cycle leaves unplaced.
pub fn linear<'k, K: Ord + ?Sized>(
    rests_on: &BTreeMap<&'k K, Vec<&'k K>>,
) -> Result<Vec<&'k K>, &'k K> {
    let keys: Vec<&'k K> = rests_on.keys().copied().collect();
    let mut above: Vec<Vec<usize>> = vec![Vec::new(); keys.len()];
    let mut waiting = vec![0_usize; keys.len()];
    for (at, below) in rests_on.values().enumerate() {
        for under in below {
            if let Ok(under) = keys.binary_search(under) {
                above[under].push(at);
                waiting[at] += 1;
            }
        }
    }
    // The heap holds indices into the sorted keys, so an index orders as its key.
    let mut ready: BinaryHeap<Reverse<usize>> = (0..keys.len())
        .filter(|&at| waiting[at] == 0)
        .map(Reverse)
        .collect();
    let mut order = Vec::with_capacity(keys.len());
    while let Some(Reverse(at)) = ready.pop() {
        order.push(keys[at]);
        for &over in &above[at] {
            waiting[over] -= 1;
            if waiting[over] == 0 {
                ready.push(Reverse(over));
            }
        }
    }
    match (0..keys.len()).find(|&at| waiting[at] > 0) {
        Some(stuck) => Err(keys[stuck]),
        None => Ok(order),
    }
}

/// The least set that holds `from` and every key that an edge of a key in it
/// leads to.
///
/// `edges` answers each key once, so a cycle ends the walk. To leave `from`
/// itself out, start from its edges.
pub fn reach<K: Ord + Clone, I: IntoIterator<Item = K>>(
    from: impl IntoIterator<Item = K>,
    mut edges: impl FnMut(&K) -> I,
) -> BTreeSet<K> {
    let mut pending: Vec<K> = from.into_iter().collect();
    let mut found = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if !found.contains(&key) {
            pending.extend(edges(&key));
            found.insert(key);
        }
    }
    found
}

/// The strongly connected components of the graph whose edges `edges` gives,
/// over every key that `keys` names and every key that an edge reaches.
/// Each component comes after every component that its edges reach, so the
/// first component reaches no other. A component holds its keys in the order
/// in which the walk met them.
///
/// The walk is Tarjan's, with an explicit stack, so a long chain of edges
/// does not grow the call stack.
pub fn components<K: Ord + Clone, I: IntoIterator<Item = K>>(
    keys: impl IntoIterator<Item = K>,
    mut edges: impl FnMut(&K) -> I,
) -> Vec<Vec<K>> {
    struct Mark {
        index: usize,
        low: usize,
        on_stack: bool,
    }
    let mut marks: BTreeMap<K, Mark> = BTreeMap::new();
    let mut stack: Vec<K> = Vec::new();
    let mut out: Vec<Vec<K>> = Vec::new();
    for root in keys {
        if marks.contains_key(&root) {
            continue;
        }
        // Each frame is a key and the edges that it has not yet followed.
        let mut frames: Vec<(K, std::vec::IntoIter<K>)> = Vec::new();
        let index = marks.len();
        marks.insert(
            root.clone(),
            Mark {
                index,
                low: index,
                on_stack: true,
            },
        );
        stack.push(root.clone());
        let next: Vec<K> = edges(&root).into_iter().collect();
        frames.push((root, next.into_iter()));
        while let Some((key, rest)) = frames.last_mut() {
            if let Some(to) = rest.next() {
                match marks.get(&to) {
                    None => {
                        let index = marks.len();
                        marks.insert(
                            to.clone(),
                            Mark {
                                index,
                                low: index,
                                on_stack: true,
                            },
                        );
                        stack.push(to.clone());
                        let next: Vec<K> = edges(&to).into_iter().collect();
                        frames.push((to, next.into_iter()));
                    }
                    Some(mark) if mark.on_stack => {
                        let reached = mark.index;
                        if let Some(from) = marks.get_mut(key) {
                            from.low = from.low.min(reached);
                        }
                    }
                    Some(_) => {}
                }
                continue;
            }
            let key = key.clone();
            frames.pop();
            let (index, low) = marks
                .get(&key)
                .map_or((0, 0), |mark| (mark.index, mark.low));
            if let Some((parent, _)) = frames.last() {
                if let Some(mark) = marks.get_mut(parent) {
                    mark.low = mark.low.min(low);
                }
            }
            if index == low {
                let mut component = Vec::new();
                while let Some(top) = stack.pop() {
                    if let Some(mark) = marks.get_mut(&top) {
                        mark.on_stack = false;
                    }
                    let done = top == key;
                    component.push(top);
                    if done {
                        break;
                    }
                }
                component.reverse();
                out.push(component);
            }
        }
    }
    out
}

/// For this library's own code; no promise. A depth-first walk; each key settles after its expansion.
#[doc(hidden)]
pub struct Topo<K, V> {
    path: Vec<K>,
    settled: BTreeMap<K, V>,
    order: Vec<K>,
}

impl<K, V> Default for Topo<K, V> {
    fn default() -> Self {
        Topo {
            path: Vec::new(),
            settled: BTreeMap::new(),
            order: Vec::new(),
        }
    }
}

impl<K: Ord + Clone, V: Clone> Topo<K, V> {
    /// The value of `key`, from `expand` once per key; `cycle` gets a path from `key` to `key`.
    pub fn settle<E>(
        &mut self,
        key: &K,
        cycle: impl FnOnce(Vec<K>) -> E,
        expand: impl FnOnce(&mut Self) -> Result<V, E>,
    ) -> Result<V, E> {
        if let Some(value) = self.settled.get(key) {
            return Ok(value.clone());
        }
        if let Some(from) = self.path.iter().position(|on| on == key) {
            let mut path = self.path[from..].to_vec();
            path.push(key.clone());
            return Err(cycle(path));
        }
        self.path.push(key.clone());
        let value = expand(self);
        self.path.pop();
        let value = value?;
        self.settled.insert(key.clone(), value.clone());
        self.order.push(key.clone());
        Ok(value)
    }

    /// Every settled key, each after the keys it expanded into.
    pub fn into_order(self) -> Vec<K> {
        self.order
    }
}

#[cfg(test)]
mod tests {
    use super::{components, linear};
    use std::collections::BTreeMap;

    #[test]
    fn parents_first_and_ties_by_key() {
        // c rests on d; a and b on nothing: a, b, d, then c.
        let rests_on: BTreeMap<&str, Vec<&str>> = BTreeMap::from([
            ("c", vec!["d"]),
            ("a", vec![]),
            ("d", vec!["x"]),
            ("b", vec![]),
        ]);
        assert_eq!(linear(&rests_on), Ok(vec!["a", "b", "d", "c"]));
    }

    #[test]
    fn components_come_after_the_components_that_they_reach() {
        // a → b ⇄ c → d, and e alone.
        let edges: BTreeMap<&str, Vec<&str>> = BTreeMap::from([
            ("a", vec!["b"]),
            ("b", vec!["c"]),
            ("c", vec!["b", "d"]),
            ("d", vec![]),
            ("e", vec![]),
        ]);
        let found = components(edges.keys().copied(), |key| edges[key].clone());
        assert_eq!(found, vec![vec!["d"], vec!["b", "c"], vec!["a"], vec!["e"]]);
    }

    #[test]
    fn a_long_chain_does_not_grow_the_call_stack() {
        let found = components(0..200_000u32, |key| {
            (*key + 1 < 200_000).then_some(*key + 1)
        });
        assert_eq!(found.len(), 200_000);
        assert_eq!(found[0], vec![199_999]);
    }

    #[test]
    fn a_cycle_names_its_least_key() {
        let rests_on: BTreeMap<&str, Vec<&str>> =
            BTreeMap::from([("a", vec![]), ("b", vec!["c"]), ("c", vec!["b"])]);
        assert_eq!(linear(&rests_on), Err("b"));
    }
}
