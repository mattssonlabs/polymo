# How we write code

`ast-grep scan` finds what a tool can see, and each rule in [`lints`](lints) says what to do instead. This file has the rest.

The code on `main` is the example to follow. `crates/workspace` and `crates/release/src/plan.rs` show the style best.

## Before you write

Write the types, the function names and one call of the new code first. Then say what it does in one sentence with only those names, like "a plan turns changes into releases". If the sentence needs other words, the names are wrong.

- Use the usual word: `dependencies`, not `links`. One word for each thing, and one thing for each word.
- Look for a library before you write a parser, a client or an algorithm, and for a function in the libraries we already have.
- A function that only a later pull request needs comes with that one, unless it completes the interface that this one is about.

## Names

- A function is named after what it does. `find_` looks for something that may not be there, `combine_`, `collect_` or `bump_` make something.
- A type is named after what it is to the user, not after its shape: `ReleaseNote`, not `Text`. `description`, not `text`.
- A crate or file is named after what's in it. Not `support`, `model` or `utils`.

## Structure

- Every fact is in one place. Two fields that have to match should be one: a map, not a list and its indexes.
- A wrong state can't be made. A plan with mistakes is an error, not a plan with a list of problems.
- General code doesn't know about specific code. A project doesn't know its workspace, and `crates/dependencies` doesn't know what a project is.
- A function does one thing. If its name needs an "and", split it.
- No layer without a reason. A wrapper type stops a real mistake or holds a rule, and a helper does more than hide an `if`.

## Text

- A comment gives a reason, a limit or an example that the code can't show. It doesn't repeat the name, and doesn't say who calls the code.
- An error says what's wrong, where, and what to do about it.
- The description of a crate says what it is and then what it can do: "A generic dependency graph with topological sorting and cycle detection".

## Before you open a pull request

Read the whole diff again as if someone else wrote it, and answer these. Fix what you find, and don't list it in the pull request.

1. What would you improve in the structure? In the names? In how each public type is used?
2. Which public functions have no caller here, and why are they here already?
3. Which of this does a library already do?
4. Which case would a careful reader ask about that has no test?

Leave approved code as it is, unless the change needs it. When a review comment is about a rule, fix it everywhere in the pull request, and add it to `lints` if a tool can see it, or here if not.
