# Complexity Metrics for Rust

This document collects the complexity-related discussion: Rust measurement tools,
Clippy's `cognitive_complexity` lint, Sonar's cognitive-complexity model, empirical
limitations, configuration, and licensing.

This is a reference document, not a complexity report for `dlurl`. The commands
below were discussed but were not executed while creating this document. Upstream
implementation and licensing details can change; check the tool version you use.

## Cyclomatic Versus Cognitive Complexity

- **Cyclomatic complexity** measures independent paths through control flow.
  It is useful for reasoning about branching and testing, but is not a direct measure
  of readability.
- **Cognitive complexity** attempts to approximate how difficult control flow is
  to understand. The scoring rules depend on the implementation: Clippy and Sonar
  do not calculate the same metric.
- Neither metric captures all the context needed to understand code, such as
  domain knowledge, naming, hidden side effects, or dependencies.

## Rust Measurement Tools

[Mozilla's rust-code-analysis][rust-code-analysis] measures cyclomatic complexity,
cognitive complexity, lines of code, and other metrics for Rust.

Install the standalone CLI; no application dependency is needed:

```sh
cargo install rust-code-analysis-cli
```

Analyze the Rust source:

```sh
rust-code-analysis-cli -m -p src
```

Request machine-readable JSON:

```sh
rust-code-analysis-cli -m -p src -O json --pr
```

These commands were recommended in an earlier session and have not been validated
against an installed CLI version here. Check `rust-code-analysis-cli --help` for
version-specific options.

The tool reports metrics at function and broader scope levels, allowing review
of individual complex functions rather than only project-wide averages.

Clippy is not a substitute for a cyclomatic-complexity measurement tool. Its
historically named `cyclomatic_complexity` lint became `cognitive_complexity`,
which is a different measure. Do not assume that scores from different tools are
interchangeable without checking their implementations.

## Clippy's Cognitive Complexity Lint

`clippy::cognitive_complexity` flags functions whose control-flow score exceeds
a configured threshold. Its diagnostic suggests splitting the function into smaller
functions; there is no automatic fix.

### Defaults

| Setting | Value |
| --- | --- |
| Lint group | `restriction` |
| Enabled by default | No |
| Enabled by `clippy::all` or `clippy::pedantic` | No |
| Default threshold | 25 |
| Warning condition | Score is greater than the threshold |

### What the Current Upstream Implementation Counts

| Construct | Effect |
| --- | --- |
| Starting score | 1 |
| Each `if`, including `else if` | +1 |
| Each `match` with more than one arm | +1 |
| Each match arm with a guard | +1 |
| Explicit `return` expressions | Reduce the score, subject to implementation details |

The return adjustment is unusual. The implementation counts explicit returns
with a traversal-specific exclusion for consecutive return expressions. For a
body whose type is `Result`, it subtracts that count; otherwise, it subtracts
half the count using integer division. It applies the subtraction only if the
score is at least the adjustment, avoiding unsigned underflow.

Important consequences:

- **Nesting has no extra penalty.** Ten nested `if` expressions and ten sequential
  `if` expressions contribute the same amount from those expressions.
- A large `match` does not receive one point per arm.
- Loops and Boolean operators are not directly assigned points by this scoring
  visitor. Compiler lowering can affect which expressions it sees.
- Difficult naming, complicated types, hidden side effects, and required context
  are not measured.
- Closure bodies are excluded from the enclosing function's traversal and are
  checked separately.
- Functions identified as tests are skipped.
- Functions whose body span originates in macro expansion are skipped.

These details describe the upstream implementation inspected during the
conversation, not a guarantee for every Rust toolchain.

### Enable the Lint

For a one-off check:

```sh
cargo clippy --all-targets -- -W clippy::cognitive_complexity
```

Or persist the lint level in `Cargo.toml`:

```toml
[lints.clippy]
cognitive_complexity = "warn"
```

Configure the threshold separately in `clippy.toml`:

```toml
cognitive-complexity-threshold = 25
```

Setting the threshold alone does **not** enable the lint. These examples are
reference configuration, not a statement about this repository's current setup.

### How Much Should the Score Be Trusted?

Clippy's own documentation explicitly warns that the lint does not reliably
measure how hard a function is to understand. It keeps the lint in `restriction`
so users do not mistake it for a dependable measurement tool.

Use a warning as a prompt to review the function, not proof that the function is
poorly designed. Extracting meaningful operations can improve readability;
extracting arbitrary helpers merely to lower the score can make code harder to
follow.

Clippy suggests considering these alternatives:

- [`excessive_nesting`][excessive-nesting] when deep nesting is the concern.
- [`too_many_lines`][too-many-lines] when oversized functions are the concern.

These are also heuristics, but they state more directly what they measure.

See the [official lint documentation][clippy-lint],
[current implementation][clippy-source], and [configuration source][clippy-config].

## Sonar's Cognitive-Complexity Model

Sonar's model is a well-known, readability-oriented heuristic, publicly described
in its [Cognitive Complexity white paper][sonar-paper]. Its basic principles are:

1. Ignore structures that provide readable shorthand.
2. Add points for breaks in linear control flow.
3. Add further points when flow-breaking structures are nested.

Compared with Clippy's current lint:

- **Nesting costs extra:** nested conditions score higher than flat ones.
- Control-flow breaks contribute to the score under a more detailed specification.
- Some readable shorthand is deliberately discounted.
- Ordinary function calls do not add points, encouraging meaningful decomposition.
  Recursion cycles receive special treatment in the specification.

The white paper includes detailed rules for conditions, loops, switches, exception
handlers, sequences of logical operators, labeled jumps, and recursion. Language
analyzers adapt those rules to their language constructs.

Do not treat Clippy's score as an implementation of Sonar's model, or either
cognitive-complexity score as a count of independent execution paths.

### Is Sonar's Model Considered the Best?

**There is no established scientific consensus that it is the best measure of
code understandability.** Empirical evidence is mixed:

- A [2023 empirical evaluation][empirical-evaluation] found cognitive complexity
  correlated with understandability approximately as much as traditional metrics.
  Prediction models using it performed extremely similarly to models using only
  traditional measures.
- A [study involving 216 junior developers][junior-developers] found cognitive
  complexity slightly better than cyclomatic complexity for predicting perceived
  understandability, but neither was a strong predictor.

Sonar's treatment of nesting makes it a more plausible control-flow readability
warning than Clippy's current lint. That is a practical judgment, not evidence
that its score is an objective quality measurement.

The model still cannot account well for domain knowledge, naming, hidden
relationships, or whether decomposition makes readers jump among multiple files.
Use it to identify review candidates, not to rank developers or mechanically
force every function below a number.

## Is Sonar's Model Open Source?

Distinguish the specification from particular implementations and products.

| Item | Status |
| --- | --- |
| Algorithm/specification | Publicly documented in the white paper, including scoring rules; not a secret algorithm |
| Many current Sonar analyzers | Source available under the Sonar Source-Available License (SSAL), not OSI open source |
| Some older implementations | Released under open-source licenses; inspect the exact version and files |

SSAL publishes source and grants rights to use, copy, modify, and redistribute it,
but restricts competing uses. That restriction is why **source available is not
open source** in the OSI sense. Sonar explicitly explains this distinction on its
[source-available licensing page][sonar-licensing]. Do not infer that every Sonar
component has the same license.

For concrete examples:

- The current [SonarJS license][sonarjs-license] is SSAL.
- The archived standalone [eslint-plugin-sonarjs][eslint-sonarjs] includes a
  cognitive-complexity implementation released under LGPL-3.0-or-later. Verify the
  license on the particular revision you intend to reuse.

For a Rust implementation, the public specification provides a basis for writing
an implementation of the scoring model. Do not assume copying current analyzer
code comes with permissive reuse rights. Check applicable licenses before reuse;
this document is not legal advice.

## Practical Recommendation

- Use `rust-code-analysis-cli` when you want Rust complexity measurements,
  especially cyclomatic complexity and machine-readable reports.
- Use Clippy's `cognitive_complexity` only as an optional review signal, with an
  understanding of its limited scoring model.
- Consider `excessive_nesting` and `too_many_lines` for more explicit lint policies.
- Prefer meaningful simplification over metric-driven helper extraction.
- If adopting Sonar-style scoring, document the implementation, tool version,
  threshold, and exceptions. Scores from different models are not interchangeable.

## Sources

[rust-code-analysis]: https://github.com/mozilla/rust-code-analysis
[clippy-lint]: https://rust-lang.github.io/rust-clippy/master/index.html#cognitive_complexity
[clippy-source]: https://github.com/rust-lang/rust-clippy/blob/master/clippy_lints/src/cognitive_complexity.rs
[clippy-config]: https://github.com/rust-lang/rust-clippy/blob/master/clippy_config/src/conf.rs
[excessive-nesting]: https://rust-lang.github.io/rust-clippy/master/index.html#excessive_nesting
[too-many-lines]: https://rust-lang.github.io/rust-clippy/master/index.html#too_many_lines
[sonar-paper]: https://www.sonarsource.com/docs/CognitiveComplexity.pdf
[empirical-evaluation]: https://dl.acm.org/doi/10.1016/j.jss.2022.111561
[junior-developers]: https://arxiv.org/abs/2303.07722v1
[sonar-licensing]: https://www.sonarsource.com/open-source/source-available/
[sonarjs-license]: https://github.com/SonarSource/SonarJS/blob/master/LICENSE.txt
[eslint-sonarjs]: https://github.com/SonarSource/eslint-plugin-sonarjs
