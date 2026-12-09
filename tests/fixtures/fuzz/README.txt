Inputs that once made a fuzzer fail (docs/test-coverage.md, "Damaged files"),
kept as regression tests; each is refused or plays now.

saves/  damaged copies of our own save fixtures (tests/saves), as they are;
        crates/ai/tests/save_fuzz.rs damaged_saves_that_once_failed_are_refused_or_play.
maps/   damaged maps of the install, as patches: the seed map's name, the
        length and the changed bytes (the install's files are not ours to
        commit); crates/ai/tests/map_fuzz.rs
        damaged_maps_that_once_failed_are_refused_or_play applies them.
