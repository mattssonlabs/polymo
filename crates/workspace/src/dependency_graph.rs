use std::collections::BTreeSet;

use petgraph::{
    algo::{astar, toposort},
    prelude::DiGraphMap,
};

/// What depends on what, by index. Doesn't know what the indexes stand for.
#[derive(Debug)]
pub struct DependencyGraph {
    /// Goes from a dependency to the ones that depend on it.
    dependents: DiGraphMap<usize, ()>,
    sorted: Vec<usize>,
}

/// Indexes that depend on each other. Each depends on the next one, and the last on the first.
#[derive(Debug, PartialEq, Eq)]
pub struct Cycle(pub Vec<usize>);

impl DependencyGraph {
    /// Each pair is an index and one that it depends on. Indexes go from 0 up to `size`.
    pub fn new(size: usize, dependencies: &BTreeSet<(usize, usize)>) -> Result<Self, Cycle> {
        let mut dependents = DiGraphMap::new();
        // Without this, petgraph puts the last ones first where the order doesn't matter
        for index in (0..size).rev() {
            dependents.add_node(index);
        }
        for (dependent, dependency) in dependencies {
            dependents.add_edge(*dependency, *dependent, ());
        }
        let sorted = toposort(&dependents, None)
            .map_err(|cycle| find_cycle(&dependents, cycle.node_id()))?;
        Ok(Self { dependents, sorted })
    }

    /// The ones that depend on this one directly.
    pub fn dependents_of(&self, index: usize) -> impl Iterator<Item = usize> {
        self.dependents.neighbors(index)
    }

    /// Every index after its dependencies.
    pub fn sorted(&self) -> impl Iterator<Item = usize> {
        self.sorted.iter().copied()
    }
}

/// Finds the way from an index back to itself. petgraph only says that there is one.
fn find_cycle(dependents: &DiGraphMap<usize, ()>, index: usize) -> Cycle {
    let find_way = |start| astar(dependents, start, |end| end == index, |_| 1, |_| 0);
    let (_, mut way) =
        dependents.neighbors(index).find_map(find_way).expect("the index is in a cycle");
    way.reverse();
    Cycle(way)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_everything_after_its_dependencies() {
        let graph = DependencyGraph::new(4, &[(0, 1), (0, 2), (1, 3), (2, 3)].into()).unwrap();
        assert_eq!(graph.sorted().collect::<Vec<_>>(), [3, 1, 2, 0]);
        assert_eq!(graph.dependents_of(3).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn finds_a_cycle_without_what_leads_to_it() {
        let cycle = DependencyGraph::new(4, &[(0, 1), (1, 2), (2, 3), (3, 1)].into()).unwrap_err();
        assert_eq!(cycle, Cycle(vec![1, 2, 3]));
    }
}
