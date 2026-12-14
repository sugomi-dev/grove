//! The cycles of a graph: its strongly connected components that hold one.

use std::collections::{BTreeMap, BTreeSet};

/// The groups of nodes that reach each other through `edges`, sorted: every edge between two
/// nodes of a group is part of a cycle. A node alone is a group only when it points to itself.
pub fn cyclic<N: Ord + Clone>(edges: &BTreeMap<N, BTreeSet<N>>) -> Vec<BTreeSet<N>> {
    // Tarjan's algorithm, with its own stack instead of recursion: a long chain of imports
    // would overflow the thread's.
    let nodes: Vec<&N> = edges.keys().collect();
    let position: BTreeMap<&N, usize> = nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let next: Vec<Vec<usize>> = nodes
        .iter()
        .map(|node| {
            edges[*node]
                .iter()
                .filter_map(|to| position.get(to).copied())
                .collect()
        })
        .collect();
    let mut index = vec![usize::MAX; nodes.len()];
    let mut low = vec![0; nodes.len()];
    let mut on_stack = vec![false; nodes.len()];
    let mut stack = Vec::new();
    let mut counter = 0;
    let mut groups = Vec::new();
    for start in 0..nodes.len() {
        if index[start] != usize::MAX {
            continue;
        }
        // Each frame is a node and how many of its edges were followed.
        let mut frames = vec![(start, 0)];
        index[start] = counter;
        low[start] = counter;
        counter += 1;
        stack.push(start);
        on_stack[start] = true;
        while let Some(&mut (node, ref mut followed)) = frames.last_mut() {
            if let Some(&to) = next[node].get(*followed) {
                *followed += 1;
                if index[to] == usize::MAX {
                    index[to] = counter;
                    low[to] = counter;
                    counter += 1;
                    stack.push(to);
                    on_stack[to] = true;
                    frames.push((to, 0));
                } else if on_stack[to] {
                    low[node] = low[node].min(index[to]);
                }
                continue;
            }
            frames.pop();
            if let Some(&(parent, _)) = frames.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if low[node] == index[node] {
                let mut group = BTreeSet::new();
                loop {
                    let member = stack.pop().expect("the node is on the stack");
                    on_stack[member] = false;
                    group.insert(nodes[member].clone());
                    if member == node {
                        break;
                    }
                }
                if group.len() > 1 || next[node].contains(&node) {
                    groups.push(group);
                }
            }
        }
    }
    groups.sort();
    groups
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
            groups(&[
                (1, 2),
                (2, 1),
                (2, 3),
                (4, 5),
                (5, 6),
                (6, 4),
                (6, 7),
                (7, 6)
            ]),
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
