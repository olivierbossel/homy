# Release fixtures

One `<version>.dump` (`pg_dump -Fc`) per Homy release: a database made by that release and
seeded through its API (`make_release_fixture` in `homy-api/tests/it/upgrades.rs`). The release
workflow opens a pull request adding the new one. `every_release_upgrades_to_this_one` restores
each, migrates it with the current server and checks that no row is lost and members can still
sign in and read their data. Never edit or delete a fixture.
