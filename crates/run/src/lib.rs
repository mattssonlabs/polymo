//! Polymo Run: runs the tasks of the projects in a repo, in the right order. It doesn't know how
//! tasks are written down or what runs them.

mod execute;
mod interfaces;
mod plan;
mod task;
mod tasks;

pub use execute::{Outcome, execute};
pub use interfaces::{Runner, TaskSource};
pub use plan::{Plan, Step};
pub use task::{Requirement, Scope, Task, TaskList, Whose};
pub use tasks::Tasks;
