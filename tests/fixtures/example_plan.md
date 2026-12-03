# Example plan — open items

One list of everything open. Read first. Edit in the same turn an item opens or closes.

## Waiting on the owner
- [ ] Read the decisions D0–D12. Source: the lead, approved 2026-10-12.
- [x] 2026-10-12: the first report, rulings 21–57, and
  the second report, `report-two.md` marks D0, D1
  the third report. Whether the third file is still sent: asked at spec review (below).
- [ ] Probes owed by rulings: P-1 (the first service, ruling 22); the error
  code (ruling 33); P-2, P-3 as before; P-5 retired (41).
- [ ] When the first report exists (Phase 0): seed it with the sample, unmerged.
- [ ] **The design must absorb rulings 8–57 — the first track of the next session**: the target
  section is stale, then §0.1 and §3.
- [ ] Copy the candidate defects onto the working copy's board.
  **Defect 1 is already fixed:** `aaaaaaaaa` (2026-10-12) on
  `fix/example`, both lines; pushed, not yet in `master`
  (checked 2026-10-12). Defect 2 (removed in `bbbbbbbb`) still open.

## Ask the owner when the moment arrives
Ask each question when its moment arrives, not before. Each line is a trigger; when the work reaches
it, ask (AskUserQuestion), record the ruling, strike the line.
- ~~Q-A10 report location~~ — found in the docs folder 2026-10-12 (ruling 27): one folder per app. **Phase 0 report:** done.
- **Spec ready for owner review** → whether `summary.md` (now mostly decisions) is still sent to the team.
- **Starting `writing-plans`** → Q-A14: the timeline, and who else can review.
- **Phase 0, before the baseline is measured** → Q-A1: which devices (the named
  devices); Q-A1b: which environment and account.
- **Phase 0 step F, before any shared component is built** → Q-A3: the link to the shared library (ruling 7).
- **Phase 0 baseline table exists** → Q-B0-3: the target multiplier per family and any absolute ceilings.
- **Near cutover (Phase 6)** → Q-D2: freeze length, decided with the team (ruling 36).

## Next tracks, in order (after the answers)
1. The design, continued: present each section for approval.
2. Write the spec into this folder (ruling 4: local, outside git); self-review; the owner reviews.
3. `writing-plans` → the plan; then Phase 0 (the baseline on named devices,
   the version pin, contract fixtures, the open-items list).
4. Probes P-1–P-6 (the spec's §9.9) as their phases require.

## Tooling
- [x] `reportgen` — BUILT 2026-10-12 (0.1.0 `3f9e1b4`; the spec's line 270, which lists two
  extensions). The earlier "unbuilt" here was stale and repeated unchecked.
- [ ] `checkdiff` (#7, the global wishlist) — EARNED, unbuilt; recurred 2026-10-12 (the probes). Needs a go-ahead.
- [ ] `check --against <ref>` — CANDIDATE in the wishlist; second sighting added (the variant).
