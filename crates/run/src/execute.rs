use std::{num::NonZero, sync::mpsc, thread};

use anyhow::Result;

use crate::{Plan, Runner, Step};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Succeeded,
    Failed,
    /// Something it needs failed.
    Skipped,
}

/// Runs every step as soon as the ones it needs are done, several at once. When a step fails, only
/// the steps that need it are skipped. Returns the outcomes in the order of the plan.
pub fn execute(
    plan: &Plan,
    runner: &dyn Runner,
    args: &[String],
    print: &(dyn Fn(&Step, &str) + Sync),
) -> Result<Vec<Outcome>> {
    let at_once = thread::available_parallelism().map_or(1, NonZero::get);
    let mut outcomes: Vec<Option<Outcome>> = vec![None; plan.steps.len()];
    let mut started = vec![false; plan.steps.len()];
    let mut running = 0;
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        loop {
            // Steps come after what they need, so one pass also skips what needs a skipped step
            for (index, step) in plan.steps.iter().enumerate() {
                if started[index] {
                    continue;
                }
                let needed: Vec<_> = step.after.iter().map(|other| outcomes[*other]).collect();
                if needed.iter().any(|it| matches!(it, Some(Outcome::Failed | Outcome::Skipped))) {
                    started[index] = true;
                    outcomes[index] = Some(Outcome::Skipped);
                } else if running < at_once
                    && needed.iter().all(|it| *it == Some(Outcome::Succeeded))
                {
                    started[index] = true;
                    running += 1;
                    let sender = sender.clone();
                    scope.spawn(move || {
                        let args = if step.requested { args } else { &[] };
                        let result = runner.run(step, args, &|line| print(step, line));
                        sender.send((index, result)).expect("someone waits for the result");
                    });
                }
            }
            if running == 0 {
                break;
            }
            let (index, result) = receiver.recv()?;
            running -= 1;
            outcomes[index] = Some(if result? { Outcome::Succeeded } else { Outcome::Failed });
        }
        Ok(outcomes.into_iter().map(|outcome| outcome.expect("every step is done")).collect())
    })
}
