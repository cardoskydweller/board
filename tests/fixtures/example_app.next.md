# Board

Everything open in Example, in one list. Edited in the same turn an item opens or closes.

## Now

- **Build plan, being executed** — `docs/plans/build.md` (27 tasks when written).

- **Resume here (2026-10-11, after session 2):** The build runs in the worktree `../example-wt/build` (branch `sdd/build`). **Tasks 1–24 are done and reviewed.** **Task 25 (console shell) done** — review clean. **Next: Task 26, then 27 (devices)**. First command: *Resume the build from Task 26: read docs/board.md in the build worktree.* First command in the new session: *Resume the build from Task 25: read docs/board.md in the build worktree.* Budget: one implementer and one reviewer for each task.

## Next tracks, in order

1. Build (the plan above)
2. Profiles
3. Chat — **blocked on the first decision below**

## Decisions owed

- **First decision** — which chat model the app uses. Settle before track 3.
- **Name** — the codename is `example`. Settle before launch.

## Decisions taken

- **The app uses MVVM.** Settled in the spec.
- Console origin: the server allows one credentialed origin (`WEB_ORIGIN`), and the console runs on another port. Task 25 review.
- **Decision — web URLs.** The app serves its pages under one origin.

## Legal

- Retention window to state in the privacy policy.
- Consent records keep only the latest grant per version.

## Deferred code findings (Build; the ledger has the full lines)

- Keys never expire from the cache. Task 9 review.
- Cold start returns 503 while the first fetch runs. Task 13 review.
- Tooling: `examplectl gate --dir <workspace>` passes without a config. Fix candidate: check the config first. Task 20 review.
- Vendor revocation, unverified: does the revoke call return 200 for an invalid token? Task 9 review.
- Vendor events are not checked for freshness. Task 13 review.
- Accessibility: the home screen has no label for its settings icon. Task 21 review.

## From the final review (2026-10-11)

- A retry budget of 17 minutes applies to recurring jobs. Final review.

### Server: deploy and configuration

- A request id is logged as sent. Final review.

## Before the first deploy (server)

- Set the production origin. Final review.
- Rotate the signing key before launch. Final review.

## Environment

- Postgres 17 only.
