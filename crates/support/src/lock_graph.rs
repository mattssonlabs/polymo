use std::collections::BTreeSet;

/// A package in a lockfile that lists every package once, like Cargo.lock and uv.lock.
pub struct LockedPackage {
    /// The name and the exact version.
    pub id: String,
    /// Whether it comes from this repo.
    pub is_local: bool,
    /// The packages it uses, by their index in the same list.
    pub uses: Vec<usize>,
}

/// The external packages that a package uses, directly or through others.
pub fn find_external(packages: &[LockedPackage], start: usize) -> BTreeSet<String> {
    let mut visited = BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(index) = queue.pop() {
        queue.extend(packages[index].uses.iter().filter(|used| visited.insert(**used)));
    }
    let external = visited.into_iter().map(|index| &packages[index]);
    external.filter(|package| !package.is_local).map(|package| package.id.clone()).collect()
}
