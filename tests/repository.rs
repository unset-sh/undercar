//! Undercar's own notes must follow the rules it asks of others.
use undercar::{links::Index, report, snapshot::Snapshot};

#[test]
fn this_repository_follows_the_naming_standard() {
    let files = Snapshot::worktree().unwrap();
    let problems = report::problems(&files, &Index::build(&files));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
