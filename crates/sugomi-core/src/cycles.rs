//! The cycles of a graph: its strongly connected components that hold one.

use std::collections::{BTreeMap, BTreeSet};

/// The groups of nodes that reach each other through `edges`, sorted: every edge between two
/// nodes of a group is part of a cycle. A node alone is a group only when it points to itself.
pub fn cyclic<N: Ord + Clone>(_edges: &BTreeMap<N, BTreeSet<N>>) -> Vec<BTreeSet<N>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(u32, u32)]) -> BTreeMap<u32, BTreeSet<u32>> {
        let mut graph: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for &(from, to) in edges {
            graph.entry(from).or_default().insert(to);
            graph.entry(to).or_default();
        }
        graph
    }

    fn groups(edges: &[(u32, u32)]) -> Vec<Vec<u32>> {
        cyclic(&graph(edges))
            .into_iter()
            .map(|group| group.into_iter().collect())
            .collect()
    }

    #[test]
    fn a_graph_without_cycles_has_no_groups() {
        assert!(groups(&[(1, 2), (2, 3), (1, 3)]).is_empty());
    }

    #[test]
    fn each_cycle_is_a_group_and_a_node_on_two_cycles_joins_them() {
        assert_eq!(
            groups(&[(1, 2), (2, 1), (2, 3), (4, 5), (5, 6), (6, 4), (6, 7), (7, 6)]),
            [vec![1, 2], vec![4, 5, 6, 7]]
        );
    }

    #[test]
    fn a_node_that_points_to_itself_is_a_cycle() {
        assert_eq!(groups(&[(1, 1), (1, 2)]), [vec![1]]);
    }

    #[test]
    fn a_long_chain_does_not_overflow_the_stack() {
        let mut edges: Vec<(u32, u32)> = (0..100_000).map(|n| (n, n + 1)).collect();
        edges.push((100_000, 0));
        assert_eq!(groups(&edges)[0].len(), 100_001);
    }
}
