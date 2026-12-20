# Paper experiments

Harnesses behind section 7 of the paper. Not part of the workspace.

```sh
cd docs/paper/experiments
CARGO_TARGET_DIR=../../../target cargo run --bin normalizer_commutativity

# Needs a throwaway Postgres; the harness drops and recreates the control-plane tables.
TEST_DATABASE_URL=postgres://localhost/cp_test CARGO_TARGET_DIR=../../../target cargo run --release --bin store_concurrency
```

`store_concurrency` prints one line per experiment (C1 to C4, and C3b for the transactional publish). Failure counts in C1 vary from run to run with scheduling.
