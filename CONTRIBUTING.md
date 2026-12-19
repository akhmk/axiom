# Contributing to AXIOM

Read [AGENTS.md](AGENTS.md), [progress](PROGRESS.md), and [development setup](docs/engineering/DEVELOPMENT_SETUP.md). Work on a focused branch from reviewed `main`, preserve unrelated work, and submit a pull request with what changed, tests run, limitations, and any boundary or dependency changes. Do not merge unreviewed changes.

Before requesting review, run the [local checks](docs/engineering/CI_STRATEGY.md). Test the real CLI where the process contract changes. Add a regression test that would fail without the change. Document any unchecked platforms or gates rather than assuming a pass.

Use synthetic fixtures only. Keep credentials, local configuration, profiling outputs and generated build files out of the diff. Follow the [dependency policy](docs/engineering/DEPENDENCY_POLICY.md) and route security issues via [SECURITY.md](SECURITY.md), not public issues.

The repository retains MIT. Retain required third-party notices if dependencies or assets are ever added. Commercial licensing, external-contributor terms, and product-name clearance are separate decisions, not implied by this workflow.
