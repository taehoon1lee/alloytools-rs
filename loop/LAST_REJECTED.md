# Last iteration was REJECTED and reverted by the driver
Iteration 13 (20261201-172114). Its commits are kept on branch `rejected/iter-013-20261201-172114` (inspect with `git log rejected/iter-013-20261201-172114` / `git diff 27ce17afa3d0050016173725289b44427eafc143 rejected/iter-013-20261201-172114`).
Reason: crates/ reference harness answers or the Java oracle

Gate output (head):
```
crates/ must not read harness answers or run the Java oracle; offending lines:
crates/alloy-cli/src/viz_model.rs:4://! Java: VizOracle model dump (harness/java-oracle).
```

Read this, learn from it (see loop/NOTES.md), then `git rm loop/LAST_REJECTED.md` in your iteration's commit.
