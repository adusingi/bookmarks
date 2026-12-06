# Contributing to Bookmarks

## Development workflow

1. Start from the `development` branch.
2. Make the smallest coherent change that solves the problem.
3. Run the narrowest useful verification first.
4. Update nearby docs when behavior or setup changes.

## Local setup

Follow [README.md](./README.md) for day-to-day development or [docs/RUNBOOK.md](./docs/RUNBOOK.md) for more operational detail.

## Verification

Use the smallest relevant checks for your change first. The full list (the
same checks CI runs) is in [docs/RUNBOOK.md, "Checks"](./docs/RUNBOOK.md#checks-the-same-as-ci).
The common ones:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm lint && pnpm typecheck && pnpm web:build
pnpm check:conflicts
```

If your change affects saving, sign-in, the agent surfaces (`/mcp`, `/utcp`,
OAuth) or deployment, include the manual verification notes (for example a
run against `pnpm exec wrangler dev` with a local D1) in your pull request.

## Pull requests

- Keep PRs focused.
- Describe what changed and how you verified it.
- Call out anything still unverified or any follow-up work.
