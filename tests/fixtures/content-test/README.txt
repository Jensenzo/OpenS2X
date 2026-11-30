The test set of our own (docs/extending.md, "A set of the project's own").
Made by code (crates/viewer/src/content.rs); nothing of the original game is in it.
It is the least that lets the program start with no original present, show its
menu, list a map and open it. Write it anew with S2_BLESS_TEST_SET=1 cargo test
-p s2-viewer --lib content:: -- --test-threads=1.
