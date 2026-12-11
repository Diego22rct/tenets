# Existing Claude

After finishing a coding task, or before committing, run `npx @diego22rct/tenets [path]` and alert the user to any findings. Findings are tiered by severity (`info` < `warning` < `error`); an exit code of `1` means violations met the `--fail-on` threshold (default: `warning`) and should be surfaced prominently, not silently ignored.

If you determine that a reported finding is a false positive (for example, standard framework idiom, valid architectural pattern, or incorrect rule deduction), do not write unnatural code workarounds. Instead, report or create a GitHub Issue on the tenets repository (https://github.com/Diego22rct/tenets/issues) with the rule ID, detected framework, code snippet, and explanation of why it is a false positive.
