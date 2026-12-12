# Measuring and reporting

Freeze representative workload sizes, input hashes, commands, and comparators before optimizing. Verify every full workload output, including exit status and stderr. Build the candidate in release mode with locked dependencies.

Run the reference and candidate sequentially on the same host, fixtures, and environment with identical output handling. Use measured warm-ups and repeated samples, with alternating program order when practical. Record warm-cache protocol, tool versions, CPU, OS, memory, executable identities, and command lines. Use a tool that measures peak resident set size and document whether the figure covers a process or a process tree.

Use wall-time samples and peak-RSS samples to find reproducible bottlenecks. Consider parsing, buffer growth, unnecessary allocation or cloning, and expensive lookups. Keep the change only after verifying behavior again, then collect a fresh measurement on the resulting binary. Preserve regressions and missing measurements in the report.

Report median and variability by workload, samples and raw evidence paths, public and holdout counts separately, supported and excluded behavior, and measured improvements or shortfalls. Record which agent performed each phase, commands and exit statuses, manual interventions, and model, tool, or usage metrics when the environment exposes them. State the tested scope when describing outcomes.
