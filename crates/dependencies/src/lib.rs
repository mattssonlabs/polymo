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
    /// Each edge goes from an item to one of its dependencies. The nodes are indexes in `items`,
    /// because petgraph can only use nodes that are `Copy` here.
    graph: DiGraphMap<usize, ()>,
    sorted: Vec<usize>,
}

/// Each item depends on the next one, and the last on the first.
#[derive(Debug, PartialEq, Eq)]
pub struct Cycle<T>(pub Vec<T>);

impl<T: Clone + Eq + Hash> DependencyGraph<T> {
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
        // When two items don't depend on each other, petgraph puts the one added last first. Adding
        // them backwards makes up for that
        for index in (0..items.len()).rev() {
            graph.add_node(index);
        }
        for (dependent, dependency) in edges {
            graph.add_edge(dependent, dependency, ());
        }
        // A topological sort puts the start of each edge first, so without `Reversed`, dependencies
        // would come last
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

    /// Every item comes after its dependencies. The same input always gives the same order.
    pub fn sorted(&self) -> Vec<&T> {
        self.sorted.iter().map(|index| &self.items[*index]).collect()
    }
}

/// petgraph only tells us one node in the cycle, so this finds the path from it back to itself.
fn find_cycle(graph: &DiGraphMap<usize, ()>, index: usize) -> Vec<usize> {
    let is_goal = |node| node == index;
    let cost_per_edge = 1;
    let no_estimate = 0;
    let find_path = |start| astar(graph, start, is_goal, |_| cost_per_edge, |_| no_estimate);
    let (_, path) =
        graph.neighbors(index).find_map(find_path).expect("the index should be in a cycle");
    path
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
