use std::fs;
use std::path::Path;
use std::process::Command;

use diffroom_lib::git::content::build_preview;
use diffroom_lib::git::status::{ChangeGroup, ChangeStatus};
use diffroom_lib::git::{open_work_tree, status_snapshot};
use tempfile::TempDir;

fn git(cwd: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Diffroom Test")
        .env("GIT_AUTHOR_EMAIL", "test@diffroom.local")
        .env("GIT_COMMITTER_NAME", "Diffroom Test")
        .env("GIT_COMMITTER_EMAIL", "test@diffroom.local")
        .status()
        .expect("spawn git");
    assert!(status.success(), "git {args:?} failed");
}

fn init_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "Diffroom Test"]);
    git(dir.path(), &["config", "user.email", "test@diffroom.local"]);
    dir
}

#[tokio::test]
async fn unstaged_modified_compares_index_to_disk() {
    let repo = init_repo();
    fs::write(repo.path().join("a.txt"), "one\n").unwrap();
    git(repo.path(), &["add", "a.txt"]);
    git(repo.path(), &["commit", "-m", "init"]);
    fs::write(repo.path().join("a.txt"), "two\n").unwrap();

    let identity = open_work_tree(repo.path()).await.unwrap();
    let snapshot = status_snapshot(&identity.root, 1).await.unwrap();
    let row = snapshot
        .rows
        .iter()
        .find(|r| r.group == ChangeGroup::Unstaged && r.path == "a.txt")
        .expect("unstaged row");
    let preview = build_preview(&identity.root, snapshot.branch.oid.as_deref(), row)
        .await
        .unwrap();
    match preview {
        diffroom_lib::git::content::Preview::Text { left, right, .. } => {
            match (left, right) {
                (
                    diffroom_lib::git::content::Side::Text {
                        text: l,
                        version_label: ll,
                        ..
                    },
                    diffroom_lib::git::content::Side::Text {
                        text: r,
                        version_label: rl,
                        ..
                    },
                ) => {
                    assert_eq!(l, "one\n");
                    assert_eq!(r, "two\n");
                    assert_eq!(ll, "Index");
                    assert_eq!(rl, "Working Tree");
                }
                _ => panic!("expected text sides"),
            }
        }
        other => panic!("unexpected preview {other:?}"),
    }
}

#[tokio::test]
async fn staged_then_modified_produces_two_rows() {
    let repo = init_repo();
    fs::write(repo.path().join("a.txt"), "base\n").unwrap();
    git(repo.path(), &["add", "a.txt"]);
    git(repo.path(), &["commit", "-m", "init"]);
    fs::write(repo.path().join("a.txt"), "staged\n").unwrap();
    git(repo.path(), &["add", "a.txt"]);
    fs::write(repo.path().join("a.txt"), "worktree\n").unwrap();

    let identity = open_work_tree(repo.path()).await.unwrap();
    let snapshot = status_snapshot(&identity.root, 1).await.unwrap();
    assert_eq!(snapshot.rows.len(), 2);

    let staged = snapshot
        .rows
        .iter()
        .find(|r| r.group == ChangeGroup::Staged)
        .unwrap();
    let unstaged = snapshot
        .rows
        .iter()
        .find(|r| r.group == ChangeGroup::Unstaged)
        .unwrap();

    let staged_preview =
        build_preview(&identity.root, snapshot.branch.oid.as_deref(), staged)
            .await
            .unwrap();
    let unstaged_preview =
        build_preview(&identity.root, snapshot.branch.oid.as_deref(), unstaged)
            .await
            .unwrap();

    match staged_preview {
        diffroom_lib::git::content::Preview::Text { left, right, .. } => {
            assert!(matches!(
                left,
                diffroom_lib::git::content::Side::Text { text, .. } if text == "base\n"
            ));
            assert!(matches!(
                right,
                diffroom_lib::git::content::Side::Text { text, .. } if text == "staged\n"
            ));
        }
        other => panic!("{other:?}"),
    }
    match unstaged_preview {
        diffroom_lib::git::content::Preview::Text { left, right, .. } => {
            assert!(matches!(
                left,
                diffroom_lib::git::content::Side::Text { text, .. } if text == "staged\n"
            ));
            assert!(matches!(
                right,
                diffroom_lib::git::content::Side::Text { text, .. } if text == "worktree\n"
            ));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn initial_branch_staged_add_has_absent_left() {
    let repo = init_repo();
    fs::write(repo.path().join("new.txt"), "hello\n").unwrap();
    git(repo.path(), &["add", "new.txt"]);

    let identity = open_work_tree(repo.path()).await.unwrap();
    let snapshot = status_snapshot(&identity.root, 1).await.unwrap();
    assert!(snapshot.branch.is_initial);
    let staged = snapshot
        .rows
        .iter()
        .find(|r| r.group == ChangeGroup::Staged && r.status == ChangeStatus::Added)
        .unwrap();
    let preview = build_preview(&identity.root, snapshot.branch.oid.as_deref(), staged)
        .await
        .unwrap();
    match preview {
        diffroom_lib::git::content::Preview::Text { left, right, .. } => {
            assert!(matches!(left, diffroom_lib::git::content::Side::Absent));
            assert!(matches!(
                right,
                diffroom_lib::git::content::Side::Text { text, .. } if text == "hello\n"
            ));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn nested_folder_resolves_to_worktree_root() {
    let repo = init_repo();
    fs::create_dir_all(repo.path().join("nested/deep")).unwrap();
    fs::write(repo.path().join("nested/deep/file.txt"), "x\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-m", "init"]);

    let nested = repo.path().join("nested/deep");
    let identity = open_work_tree(&nested).await.unwrap();
    assert_eq!(
        identity.root.canonicalize().unwrap(),
        repo.path().canonicalize().unwrap()
    );
}

#[tokio::test]
async fn path_with_spaces_round_trips() {
    let repo = init_repo();
    let name = "weird path/file name.txt";
    fs::create_dir_all(repo.path().join("weird path")).unwrap();
    fs::write(repo.path().join(name), "one\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-m", "init"]);
    fs::write(repo.path().join(name), "two\n").unwrap();

    let identity = open_work_tree(repo.path()).await.unwrap();
    let snapshot = status_snapshot(&identity.root, 1).await.unwrap();
    let row = snapshot
        .rows
        .iter()
        .find(|r| r.path == name)
        .expect("row for spaced path");
    let preview = build_preview(&identity.root, snapshot.branch.oid.as_deref(), row)
        .await
        .unwrap();
    match preview {
        diffroom_lib::git::content::Preview::Text { right, .. } => match right {
            diffroom_lib::git::content::Side::Text { text, .. } => assert_eq!(text, "two\n"),
            _ => panic!("expected text"),
        },
        other => panic!("{other:?}"),
    }
}
