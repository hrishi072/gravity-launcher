//! Talks to Google. Ignored by default; CI runs it daily.

use gravity_core::{App, Arch, feed};

#[test]
#[ignore = "needs the network"]
fn every_feed_still_makes_sense() {
    let mut problems = Vec::new();
    for app in App::ALL {
        for arch in [Arch::X64, Arch::Arm64] {
            match feed::latest(app, arch) {
                Ok(r) => println!("{app} {arch:?} {}", r.id),
                Err(e) => problems.push(format!("{app} {arch:?}: {e}")),
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
