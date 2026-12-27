use std::collections::BTreeSet;

/// What depends on what, by index. Doesn't know what the indexes stand for.
#[derive(Debug)]
pub struct Graph {
    /// The ones that depend on each index.
    dependents: Vec<BTreeSet<usize>>,
    sorted: Vec<usize>,
}

/// Indexes that depend on each other. Each depends on the next one, and the last on the first.
#[derive(Debug, PartialEq, Eq)]
pub struct Cycle(pub Vec<usize>);

impl Graph {
    /// Each pair is an index and one that it depends on. Indexes go from 0 up to `size`.
    pub fn new(
        size: usize,
        dependencies: impl IntoIterator<Item = (usize, usize)>,
    ) -> Result<Self, Cycle> {
        let mut dependents = vec![BTreeSet::new(); size];
        for (dependent, dependency) in dependencies {
            dependents[dependency].insert(dependent);
        }
        let sorted = sort(&dependents)?;
        Ok(Self { dependents, sorted })
    }

    /// The ones that depend on this one directly.
    pub fn dependents_of(&self, index: usize) -> impl Iterator<Item = usize> {
        self.dependents[index].iter().copied()
    }

    /// Every index after its dependencies.
    pub fn sorted(&self) -> impl Iterator<Item = usize> {
        self.sorted.iter().copied()
    }
}

/// Visits the dependents of an index before writing it down, so the result is in reverse.
fn sort(dependents: &[BTreeSet<usize>]) -> Result<Vec<usize>, Cycle> {
    fn visit(
        index: usize,
        dependents: &[BTreeSet<usize>],
        path: &mut Vec<usize>,
        sorted: &mut Vec<usize>,
    ) -> Result<(), Cycle> {
        if sorted.contains(&index) {
            return Ok(());
        }
        if let Some(start) = path.iter().position(|other| *other == index) {
            return Err(Cycle(path[start..].iter().rev().copied().collect()));
        }
        path.push(index);
        for dependent in dependents[index].iter().rev() {
            visit(*dependent, dependents, path, sorted)?;
        }
        path.pop();
        sorted.push(index);
        Ok(())
    }

    let mut sorted = vec![];
    for index in (0..dependents.len()).rev() {
        visit(index, dependents, &mut vec![], &mut sorted)?;
    }
    sorted.reverse();
    Ok(sorted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_everything_after_its_dependencies() {
        let graph = Graph::new(4, [(0, 1), (0, 2), (1, 3), (2, 3)]).unwrap();
        assert_eq!(graph.sorted().collect::<Vec<_>>(), [3, 1, 2, 0]);
        assert_eq!(graph.dependents_of(3).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn finds_a_cycle_without_what_leads_to_it() {
        let cycle = Graph::new(4, [(0, 1), (1, 2), (2, 3), (3, 1)]).unwrap_err();
        assert_eq!(cycle, Cycle(vec![1, 2, 3]));
    }
}
