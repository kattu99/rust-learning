Rust test selection and DevX notes
Context
This note captures a discussion about useful Rust projects for improving Rippling engineer DevX, especially around local development, CI, and rippling-main test selection.

The most promising project idea is a Rust-based, explainable test selector for rippling-main, initially run in shadow mode beside the existing Python selector.

DevX project ideas
Several useful Rust projects came up:

cde-doctor-rs

A fast local diagnostic and repair engine for CDE/LDE.
Targets repeated issues around OrbStack/Colima mismatches, stale ECR auth, broken venvs, OOMs, duplicated AWS config, Docker volume issues, and generic cde local doctor gaps.
rtest-select-rs

A fast, explainable test selector for rippling-main.
Targets oversized CI selections, unclear "why did this PR run 5,000 tests?" problems, and slow local/agent test loops.
ci-explain-rs

A CLI that explains Buildkite/GitHub/Argo build failures.
Classifies failures as infra, flaky/skipped-test behavior, actual test failure, seed failure, queue capacity, auth, etc.
import-audit-rs

A usable startup/import profiler for Python.
Turns python -X importtime and profile output into actionable slow-import chains and lazy import suggestions.
uv-lock-doctor-rs

Validates uv lock/workspace health.
Checks uv version drift, pyrippler provenance, duplicate lock state, and accidental unlocked dependency changes.
hot-watch-rs

A native file watcher for hot tests and AI agents.
Helps avoid stale-code test loops when agents edit files outside the watched set.
lde-worktree-rs

Makes LDE aware of git worktrees so worktrees can safely reuse existing images/venv/cache instead of doing full setup again.
Current rippling-main test selection flow
Current CI test selection is centered around ci-scripts/buildkite/collect_dependencies.sh and the Python select-tests tool.

High-level flow:

CI writes changed-files.txt.

ci-scripts/buildkite/collect_dependencies.sh reads IS_FULL_TEST_RUN.

If this is a full run, selection method becomes everything.

If fast merge is enabled, selection method becomes fast-merge.

Otherwise CI runs:

./select-tests selection-method --paths=changed-files.txt --output=selection-method.txt
For normal PR selection, CI installs Ruff, optionally pulls a coverage graph from S3, then runs:

./select-tests \
  --paths=changed-files.txt \
  --output=pants_dependees.txt \
  --coverage-graph files_to_test_files.json
pants_dependees.txt is the selected test-file list.

CI appends required tests, annotates Buildkite, uploads artifacts, collects pytest tests, and distributes batches through collect_tests.sh and distribute_tests.sh.

Important files:

ci-scripts/buildkite/collect_dependencies.sh
ci-scripts/buildkite/select_tests.sh
ci-scripts/buildkite/collect_tests.sh
ci-scripts/buildkite/distribute_tests.sh
tools/python/select-tests/src/select_tests/select/select_handler.py
tools/python/select-tests/src/select_tests/graph/graph_handler.py
Current selector internals
The selector builds a dependents graph from:

Ruff's import graph
custom .rippling.toml dependency metadata
service graph metadata
The supported selection methods are:

coverage-dependents
direct-dependents
full-transitive-dependents
partial-transitive-dependents
everything
These are defined in:

tools/python/select-tests/src/select_tests/graph/custom_graph/custom_graph_types.py
There are about 2,275 .rippling.toml files under app/, and selection uses the nearest relevant config.

Why current selection can explode
direct-dependents does more than select literal direct dependent test files.

For a changed file, it:

selects all tests in the changed file's own source module
finds directly dependent files
for external dependent modules, selects all tests in those modules
has special __init__.py handling, where re-export dependents can cause further expansion
This explains the pattern where a small change can select thousands of tests. For example, if a core scheduling model is re-exported through scheduling/models/__init__.py, a few imports from large modules such as hub_platform can cause all tests in those modules to be selected.

Relevant file:

tools/python/select-tests/src/select_tests/select/methods/direct_dependents.py
Coverage-dependent selection
coverage-dependents is more precise. It uses:

module-scoped transitive traversal in the import graph
direct dependent test files
historical coverage graph entries from files_to_test_files.json
It then filters out selected tests that no longer exist.

Relevant file:

tools/python/select-tests/src/select_tests/select/methods/coverage_dependents.py
There is also greedy behavior. If the configured method is direct-dependents or partial-transitive-dependents and a coverage graph exists, the Python selector also tries coverage-dependents and picks whichever returns fewer tests.

Relevant file:

tools/python/select-tests/src/select_tests/select/select_handler.py
Revised approach
Reshape the Rust tool into a fast-first local selector that is useful and explainable from day one, then graduate into shadow selection in CI.

Phase 1: Fast Local Explain + Select Core
Build a concurrent Rust binary that can both select and explain, with caching from the start.

Command targets:

cde-test-select changed --explain
cde-test-select select --changed-files changed-files.txt --explain
cde-test-select explain --changed-files changed-files.txt --selected-tests pants_dependees.txt

Core features:

Infer changed files from git diff master...HEAD.
Load or generate Ruff dependents graph.
Parse .rippling.toml files concurrently.
Load coverage graph if present.
Build compact indexes:
  Path -> FileId
  FileId -> Path
  FileId -> ModuleId
  ModuleId -> test files
  FileId -> nearest .rippling.toml
  FileId -> dependents
  FileId -> coverage tests
Run selection per changed file in parallel.
Produce selected tests and recommended command:
  ./cde local test test_a.py test_b.py
Produce explain output:
  top changed files by selected count
  module-wide expansions
  __init__.py fanout
  coverage graph hits
  direct dependent module expansions
  required/override config hits
Cache graph/indexes under:
  .rtest-select/
    ruff-dependents.<git-sha>.json
    graph.<git-sha>.bin
    toml-index.<git-sha>.bin
    module-tests.<git-sha>.bin
    coverage.<hash>.bin

Success criteria:

Warm local run under ~1s for normal PRs.
Cold run materially faster than Python after Ruff graph generation.
Explain output useful enough to answer "why did this select so many tests?"

Phase 2: CI Shadow Selector
Run Rust beside Python in CI, but do not let it control the test run yet.

Command:

cde-test-select shadow \
  --changed-files changed-files.txt \
  --python-output pants_dependees.txt \
  --coverage-graph files_to_test_files.json \
  --rust-output rust_dependees.txt \
  --report shadow-report.json

Features:

Compare Rust-selected vs Python-selected tests.
Report:
  overlap
  Python-only tests
  Rust-only tests
  count deltas
  top causes of differences
Emit Buildkite Markdown annotation.
Upload shadow-report.json.
Add Datadog metrics:
  Rust runtime
  Python/Rust diff count
  selected count delta
  cache hit/miss
Never fail CI initially.

Success criteria:

No unexplained misses.
Diff trends are understood across many real PRs.
Engineers trust the explanation even when the selector is not yet authoritative.

Phase 3: Smart Selection
Once parity is solid, improve beyond the current Python behavior.

Features:

Safer dependency-change selection instead of automatic CI-full.
More precise __init__.py re-export handling.
Detect "this selected 90% of CI-full" and explain the fanout.
Suggest .rippling.toml fixes for likely miss risk.
Feature-flag/config-aware selection.
Identify repeated fanout offenders and suggest refactors.
Optional conservative mode for AI agents:
  cde-test-select changed --mode conservative
Optional aggressive/savings mode for experiments:
  cde-test-select changed --mode coverage-first

Implementation order inside Phase 1

1. CLI skeleton and artifact IO.
2. Ruff graph subprocess integration.
3. Concurrent .rippling.toml loader.
4. Module/test-file index.
5. direct-dependents parity.
6. coverage-dependents support.
7. Explain tree.
8. Persistent cache.
9. Local git diff changed-file inference.
10. Recommended ./cde local test ... command.

Key design choice
Use Ruff as the graph source first:

python -m ruff analyze graph --direction=dependents .

Rust should optimize everything after that: indexing, selection, explainability, caching, and parallel graph walks. Later you can decide whether replacing Ruff subprocess usage is worth it.

Expected performance
Compared to current Python selection:

Workload	Python today	Parallel Rust	Likely speedup
Load .rippling.toml files	hundreds ms to seconds	tens to hundreds ms	3x-10x
Load large coverage JSON	seconds-ish if large	sub-second to seconds	2x-5x
Per-file graph traversal	okay, mostly Python object overhead	parallel, compact graph	5x-50x
Module to tests expansion	repeated filesystem/path work	precomputed indexes	10x+
Warm end-to-end selection	several seconds	100ms-1s	5x-30x
Cold selection	tens of seconds possible	3-20s	2x-10x

The whole Buildkite Select Tests stage will improve less if Docker setup, S3 downloads, pytest collection, or Ruff graph generation dominate. The local warm loop is where Rust could feel instant.

Prior art
No internal Rust replacement for select-tests surfaced in Slack or the repo scan.

External building blocks and related work:

Ruff: Rust-based Python tooling and current source of the import graph.
py-dependency-mapper: Rust plus Ruff-parser dependency mapper with reverse lookups for impact analysis.
pytest-depper: Python test selector based on AST dependency mapping.
tach: Rust-written Python modular dependency enforcement.
codegraph_python: Rust crate for parsing Python projects and extracting imports/calls/classes/functions.

None appear to match Rippling's exact needs around .rippling.toml, Buildkite artifacts, pants_dependees.txt, coverage graph selection, and current module expansion semantics.