//! Undercar's own notes must follow the rules it asks of others.
use undercar::checkout::Checkout;

#[test]
fn this_repository_follows_the_naming_standard() {
    let problems = Checkout::open().unwrap().problems();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
