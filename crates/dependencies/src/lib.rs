//! Works with anything that can depend on each other, like projects or tasks.

use std::{collections::BTreeSet, hash::Hash};

use indexmap::IndexSet;
use petgraph::{
    Direction,
    algo::{astar, toposort},
    prelude::DiGraphMap,
    visit::Reversed,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dependency<T> {
    pub dependent: T,
    pub dependency: T,
}

#[derive(Debug)]
pub struct DependencyGraph<T> {
    items: IndexSet<T>,
    /// Points from an item to its dependencies. Has their indexes, because petgraph copies them a lot.
    graph: DiGraphMap<usize, ()>,
    sorted: Vec<usize>,
}

/// Each item depends on the next one, and the last on the first.
#[derive(Debug, PartialEq, Eq)]
pub struct Cycle<T>(pub Vec<T>);

impl<T: Clone + Eq + Hash> DependencyGraph<T> {
    /// Where dependencies don't decide the order, it's the one that `items` has.
    pub fn new(
        items: impl IntoIterator<Item = T>,
        dependencies: impl IntoIterator<Item = Dependency<T>>,
    ) -> Result<Self, Cycle<T>> {
        let mut items: IndexSet<T> = items.into_iter().collect();
        let mut index_of = |item| items.insert_full(item).0;
        let edges: BTreeSet<_> = dependencies
            .into_iter()
            .map(|Dependency { dependent, dependency }| (index_of(dependent), index_of(dependency)))
            .collect();
        let mut graph = DiGraphMap::new();
        // Without this, petgraph puts the last ones first where the order doesn't matter
        for index in (0..items.len()).rev() {
            graph.add_node(index);
        }
        for (dependent, dependency) in edges {
            graph.add_edge(dependent, dependency, ());
        }
        // petgraph sorts everything before what it points to, and dependencies have to come first
        match toposort(Reversed(&graph), None) {
            Ok(sorted) => Ok(Self { items, graph, sorted }),
            Err(cycle) => {
                let indexes = find_cycle(&graph, cycle.node_id());
                Err(Cycle(indexes.into_iter().map(|index| items[index].clone()).collect()))
            }
        }
    }

    /// Only direct ones.
    pub fn dependencies_of(&self, item: &T) -> Vec<&T> {
        self.neighbors_of(item, Direction::Outgoing)
    }

    /// Only direct ones.
    pub fn dependents_of(&self, item: &T) -> Vec<&T> {
        self.neighbors_of(item, Direction::Incoming)
    }

    fn neighbors_of(&self, item: &T, direction: Direction) -> Vec<&T> {
        let Some(index) = self.items.get_index_of(item) else { return vec![] };
        let neighbors = self.graph.neighbors_directed(index, direction);
        neighbors.map(|index| &self.items[index]).collect()
    }

    /// Dependencies come first.
    pub fn sorted(&self) -> Vec<&T> {
        self.sorted.iter().map(|index| &self.items[*index]).collect()
    }
}

/// petgraph only gives one index in the cycle, so this finds the way from there back to itself.
fn find_cycle(graph: &DiGraphMap<usize, ()>, index: usize) -> Vec<usize> {
    let find_way = |start| astar(graph, start, |end| end == index, |_| 1, |_| 0);
    let (_, way) = graph.neighbors(index).find_map(find_way).expect("the index is in a cycle");
    way
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(
        items: &[&'static str],
        dependencies: &[(&'static str, &'static str)],
    ) -> Result<DependencyGraph<&'static str>, Cycle<&'static str>> {
        let dependencies = dependencies.iter().map(|(dependent, dependency)| Dependency {
            dependent: *dependent,
            dependency: *dependency,
        });
        DependencyGraph::new(items.iter().copied(), dependencies)
    }

    #[test]
    fn knows_the_order_and_both_directions() {
        let items = ["deploy", "build", "test", "install"];
        let dependencies =
            [("deploy", "test"), ("deploy", "build"), ("build", "install"), ("test", "install")];
        let graph = load(&items, &dependencies).unwrap();
        assert_eq!(graph.sorted(), [&"install", &"build", &"test", &"deploy"]);
        assert_eq!(graph.dependencies_of(&"deploy"), [&"build", &"test"]);
        assert_eq!(graph.dependents_of(&"install"), [&"build", &"test"]);
    }

    #[test]
    fn finds_a_cycle_without_what_leads_to_it() {
        let items = ["deploy", "build", "test", "install"];
        let dependencies =
            [("deploy", "build"), ("build", "test"), ("test", "install"), ("install", "build")];
        let cycle = load(&items, &dependencies).unwrap_err();
        assert_eq!(cycle, Cycle(vec!["test", "install", "build"]));
    }
}
