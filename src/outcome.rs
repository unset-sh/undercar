//! What became of the branches that agents worked on, as the history of the main branch tells it.
//! It asks no server, so it knows what the last fetch brought.
use crate::{connect::git, snapshot::Snapshot};
use std::{collections::BTreeMap, path::Path};

/// How far back it looks. The logs are kept for less.
const SINCE: &str = "--since=120 days ago";

struct Merge {
    commit: String,
    pull: String,
    /// Whether a later commit takes it back.
    reverted: bool,
}

/// The merges of the main branch, by the name of the branch that came in.
pub struct Merges {
    by_branch: BTreeMap<String, Vec<Merge>>,
}

impl Merges {
    /// Empty if no main branch was fetched here.
    pub fn read(here: &Snapshot) -> Self {
        let main = here.main().unwrap_or_default();
        let log = |only: &str, format: &str| {
            let args = ["log", SINCE, only, format, &main, "--"];
            match main.is_empty() {
                true => Ok(String::new()),
                false => git(here.root(), &args, &[], None),
            }
        };
        let all = log("--merges", "--format=%H%x1f%s").unwrap_or_default();
        let reverts = log("--grep=This reverts commit", "--format=%x1e%H%x1f%b");
        Self::parse(&all, &reverts.unwrap_or_default())
    }

    fn parse(all: &str, reverts: &str) -> Self {
        let mut undone: Vec<&str> = Vec::new();
        // The newest comes first, so it is known whether a revert was itself taken back.
        for (commit, body) in reverts.split('\x1e').filter_map(|r| r.split_once('\x1f')) {
            if undone.iter().any(|u| commit.starts_with(u)) {
                continue;
            }
            let named = body.split("This reverts commit ").skip(1);
            let named = named.filter_map(|t| t.split(|c: char| !c.is_ascii_hexdigit()).next());
            undone.extend(named.filter(|t| t.len() >= 7));
        }
        let mut by_branch: BTreeMap<String, Vec<Merge>> = BTreeMap::new();
        for line in all.lines() {
            let Some((commit, subject)) = line.split_once('\x1f') else {
                continue;
            };
            let named = subject.strip_prefix("Merge pull request #");
            let named = named.and_then(|s| s.split_once(" from "));
            let Some((pull, (_, branch))) =
                named.and_then(|(n, from)| Some((n, from.split_once('/')?)))
            else {
                continue;
            };
            by_branch.entry(branch.into()).or_default().push(Merge {
                reverted: undone.iter().any(|u| commit.starts_with(u)),
                pull: pull.into(),
                commit: commit.into(),
            });
        }
        Self { by_branch }
    }

    /// What became of a branch whose newest commit was this one when the session last saw it.
    pub fn of(&self, root: &Path, branch: &str, commit: &str) -> String {
        let within = |of: &str| {
            let args = ["merge-base", "--is-ancestor", commit, of];
            git(root, &args, &[], None).is_ok()
        };
        // A name can be used again, so this merge has to be the one that brought the commit in.
        let holds =
            |m: &&Merge| within(&format!("{}^2", m.commit)) && !within(&format!("{}^1", m.commit));
        let mut merges = self.by_branch.get(branch).into_iter().flatten();
        match merges.find(holds) {
            Some(m) if m.reverted => format!("merged as pull request {}, then reverted", m.pull),
            Some(m) => format!("merged as pull request {}", m.pull),
            None => "no merge seen".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merge_names_its_branch_and_a_later_commit_can_take_it_back() {
        let all = "aaaaaaaa1\x1fRevert \"Pump\"\nbbbbbbbb2\x1fMerge pull request #7 from org/claude/pump\ncccccccc3\x1fMerge branch 'x'\n";
        let merges = Merges::parse(
            all,
            "\x1edddddddd4\x1fThis reverts commit bbbbbbbb2, reversing\n",
        );
        let merge = &merges.by_branch["claude/pump"][0];
        assert_eq!((merge.pull.as_str(), merge.reverted), ("7", true));
        assert_eq!(merges.by_branch.len(), 1);
        let again = "\x1eeeeeeeee5\x1fThis reverts commit dddddddd4.\n\x1edddddddd4\x1fThis reverts commit bbbbbbbb2.\n";
        assert!(!Merges::parse(all, again).by_branch["claude/pump"][0].reverted);
    }
}
