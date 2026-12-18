# Changelog

## 1.8.1 (17 December 2026)

**Guide**
- The quick start names the five parts of a value (sign, comparison, number, unit and the thing that it measures) and says not to convert units.
- Section 5 adds an optional paragraph: when a tool gives you a value table, cite values by tag instead of typing them.
- Accuracy comes before format: when in doubt, keep the source words (quick start and new rule 11).

**Checker**
- Fails closed: `verdict PASS` and exit code 0 only with no finding. Any finding, a warning too, is `verdict HOLD` and exit code 1. Before, a warning gave exit code 0.

## 1.8 (17 December 2026)

**Guide**
- A value has five parts: sign, comparison, number, unit and the thing that it measures. A table shows each wrong change.
- New optional `PROCESS` label for what the writer or an agent did.
- A label and its source cover one statement, or the list directly below them.
- "No ACL label, or absence of a label, establishes verification."
- Write UNKNOWN only when the gap can change the meaning, the work, a check or a decision.
- The kind of a statement and its first source pass through every agent.
- The name is Agentic Common Language.

**Checker**
- Reads signs (including the Unicode minus), comparisons, units, percentages, scientific notation, ranges and precision.
- New findings: `VALUE_CHANGED`, `UNIT_CHANGED`, `PERCENTAGE_CHANGED`, `SIGN_CHANGED`, `OPERATOR_CHANGED`, `PRECISION_CHANGED`, `ASSOCIATION_CHANGED`, `DATE_CHANGED`.
- Code and quotations must be whole, exact copies. A shortened command is an error.
- Python and Rust print the same lines.

## 1.7 (December 2026)

- First public guide, published as a gist.
