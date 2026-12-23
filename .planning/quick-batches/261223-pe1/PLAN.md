# Phase 12 external review fix round

Start from 053d246, whose code matches reviewed commit c5efeae. Execute serially in the existing Phase 12 worktree because all three tasks share init source, test or docs files.

| Item | Issue | Expected behavior | Verification |
| --- | --- | --- | --- |
| 261223-pe2 | #129 | Refuse an existing live symbolic holder before manifest staging. Verify immediate HEAD before committing. Preserve genuine unborn and dangling post-commit verdicts. Name the acceptance flag for no-declaration recovery. | Real CLI alias and direct control, current dangling and unborn controls, recovery guidance assertion, and a live alias introduced after staging with a recursive-read negative control. |
| 261223-pe3 | #130 | Identify that generated commands inspect the holder's standard index. Explain how to inspect the original alternate index for a same-holder invocation. Keep the displayed commands read-only and scoped. | CLI test with otherwise identical standard and alternate-index fixtures, linked-holder override isolation, and generated refusal guidance checks. |
| 261223-pe4 | #128 | Confirm lock release after prepared ref refusals and after a lost reply, preserving the existing ref-kind requirement. | Check the real lock while prepared and its absence afterward. Preserve direct, moved, occupied and controlled symbolic responses. |

Keep the CLI schema and the three existing issue dispositions. Record the unlocked multi-command lost-reply observation as an unverified interleaving. Run the repository gates before feature-branch publication.
