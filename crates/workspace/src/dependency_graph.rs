use std::collections::BTreeSet;

use petgraph::{
    Direction,
    algo::{astar, toposort},
    prelude::DiGraphMap,
    visit::Reversed,
};

/// What depends on what, by index. Doesn't know what the indexes stand for.
#[derive(Debug)]
pub struct DependencyGraph {
    /// Points from an index to its dependencies.
    graph: DiGraphMap<usize, ()>,
    sorted: Vec<usize>,
}

/// Indexes that depend on each other. Each depends on the next one, and the last on the first.
#[derive(Debug, PartialEq, Eq)]
pub struct Cycle(pub Vec<usize>);

impl DependencyGraph {
    /// Each pair is an index and one that it depends on. Indexes go from 0 up to `size`.
    pub fn new(size: usize, dependencies: &BTreeSet<(usize, usize)>) -> Result<Self, Cycle> {
        let mut graph = DiGraphMap::new();
        // Without this, petgraph puts the last ones first where the order doesn't matter
        for index in (0..size).rev() {
            graph.add_node(index);
        }
        for (dependent, dependency) in dependencies {
            graph.add_edge(*dependent, *dependency, ());
        }
        // petgraph sorts everything before what it points to, and dependencies have to come first
        let sorted = toposort(Reversed(&graph), None)
            .map_err(|cycle| find_cycle(&graph, cycle.node_id()))?;
        Ok(Self { graph, sorted })
    }

    /// The ones that this one depends on directly.
    pub fn dependencies_of(&self, index: usize) -> impl Iterator<Item = usize> {
        self.graph.neighbors(index)
    }

    /// The ones that depend on this one directly.
    pub fn dependents_of(&self, index: usize) -> impl Iterator<Item = usize> {
        self.graph.neighbors_directed(index, Direction::Incoming)
    }

    /// Every index after its dependencies.
    pub fn sorted(&self) -> impl Iterator<Item = usize> {
        self.sorted.iter().copied()
    }
}

/// Finds the way from an index back to itself. petgraph only says that there is one.
fn find_cycle(graph: &DiGraphMap<usize, ()>, index: usize) -> Cycle {
    let find_way = |start| astar(graph, start, |end| end == index, |_| 1, |_| 0);
    let (_, way) = graph.neighbors(index).find_map(find_way).expect("the index is in a cycle");
    Cycle(way)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_order_and_both_directions() {
        let graph = DependencyGraph::new(4, &[(0, 1), (0, 2), (1, 3), (2, 3)].into()).unwrap();
        assert_eq!(graph.sorted().collect::<Vec<_>>(), [3, 1, 2, 0]);
        assert_eq!(graph.dependencies_of(0).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(graph.dependents_of(3).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn finds_a_cycle_without_what_leads_to_it() {
        let cycle = DependencyGraph::new(4, &[(0, 1), (1, 2), (2, 3), (3, 1)].into()).unwrap_err();
        assert_eq!(cycle, Cycle(vec![2, 3, 1]));
    }
}
