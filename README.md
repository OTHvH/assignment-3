# Assignment 3 — Available Expressions and CSE

**Course:** Formal Languages & Compilers — University of Trento

This Eta compiler uses a forward Available Expressions analysis to find arithmetic
already computed on every incoming path. Common Subexpression Elimination (CSE)
replaces a repeated calculation with a copy when a variable still holds the result
on all paths, including across basic blocks.

The analysis recognizes ordered `i64` addition, subtraction, and multiplication
over eligible variables and constants. It excludes memory, globals, and the
stack pointer. CSE leaves a computation alone if it cannot prove that a safe
result holder exists.

## Build and test

With stable Rust and Cargo, run from the repository root (PowerShell):

```powershell
$env:INSTA_UPDATE = 'no'
cargo build --workspace
cargo test --workspace
```

## Cross-block example

```powershell
$src = 'examples/assignment3/02_cross_block.eta'
cargo run --bin rwetac -- --facts available --facts-all $src
cargo run --bin rwetac -- --passes cse --dump --count $src
Select-String -Path 'examples/assignment3/02_cross_block_debug/*.debug.wtac' -Pattern 'tmp\.3 : i64'
cargo run --bin runtime -- 'examples/assignment3/02_cross_block.wat'
```

The optimized WTAC replaces `tmp.3 : i64 = a.0 + b.1` with
`tmp.3 : i64 = tmp.2`. The runtime returns `[I64(48)]`. CSE also runs with `--opt`.

## Examples and results

- [Same-block reuse](examples/assignment3/01_repeated.eta)
- [Cross-block reuse](examples/assignment3/02_cross_block.eta)
- [Branch merge](examples/assignment3/03_branch_merge.eta)
- [Reassignment](examples/assignment3/04_reassignment.eta)
- [Loop](examples/assignment3/05_loop.eta)

See the [solution description](docs/assignment3-draft.md) and the
[class compiler comparison](examples/assignment3/comparison.md) for verified
results and reproduction commands.

The class compiler is [Xaver Fabian's `compiler-construction-unitn`](https://github.com/XFabian/compiler-construction-unitn).
Its original MIT notice is included in [LICENSE](LICENSE).

<details>
<summary>Previous assignments: loop examples and diagnostic tools</summary>

## Assignment 2 — Better Diagnostics

**Course:** Formal Languages & Compilers — University of Trento  
**Authors:** Daulet Tlegenov and Othman Ouledbyi

The Eta compiler can report several errors in one run. Each diagnostic shows
the source line and underlines the part that caused the error. A second label
can point to related code, such as the declaration of a variable assigned the
wrong type. The compiler colors the headline when stdout is a terminal.

See the [short assignment write-up](docs/assignment2-writeup.md) and the
[before-and-after comparison](compaison_assign1.md) for all ten broken programs.
The [implementation notes](assignment2_doc.pdf) provide additional background.
The workspace contains the compiler (`rwetac`) and a WebAssembly runner
(`runtime`). The `for` and `do/while` loops from Assignment 1 still work.

## Requirements

- Stable Rust and Cargo via [rustup](https://rustup.rs/). The workspace uses
  Edition 2024 and selects `stable` in `rust-toolchain.toml`.
- Python 3 for the diagnostic-check and comparison scripts.
- Git and network access to download the pinned baseline for the comparison.

## Build and Run

From the repository root:

```bash
cargo build --workspace
```

Validate an Eta program without generating WebAssembly:

```bash
cargo run --bin rwetac -- --validate valid-expression.eta
```

Compile and execute it:

```bash
cargo run --bin rwetac -- valid-expression.eta
cargo run --bin runtime -- valid-expression.wat
```

The compiler writes a `.wat` file beside the input. The runtime's `Result` line
contains the returned values.

| Valid fixture | Expected runtime result |
|---|---|
| `valid-expression.eta` | `Result : [I64(18)]` |
| `valid-for.eta` | `Result : [I64(10)]` |
| `valid-do-while.eta` | `Result : [I64(1)]` |

## Diagnostic Stress Tests

To see a parser error and a type error from the same file:

```bash
cargo run --quiet --bin rwetac -- --validate broken-mixed.eta
```

To check all ten fixtures:

```bash
python3 scripts/check_diagnostics.py
```

The script checks the number of diagnostics and the nonzero exit status for
each file. It gives each case 30 seconds and writes the output to
[`diagnostics-after.txt`](diagnostics-after.txt).

| Fixture | Expected diagnostics | Coverage |
|---|---:|---|
| `broken-parser.eta` | 2 | Multiple malformed statements |
| `broken-types.eta` | 3 | Type errors across functions |
| `broken-conditions.eta` | 5 | Invalid conditions and branch/body errors |
| `broken-mixed.eta` | 2 | Syntax and type errors in one file |
| `broken-assignment.eta` | 1 | Assignment and declaration labels |
| `broken-top-level.eta` | 2 | Recovery between declarations |
| `broken-lexical.eta` | 3 | Invalid character, overflow, and a later type error |
| `broken-alignment.eta` | 1 | Tabs and wide Unicode text |
| `broken-eof.eta` | 2 | Missing initializer and closing brace |
| `broken-nested.eta` | 2 | Nested-block recovery |

## Before-and-After Comparison

```bash
python3 scripts/compare_diagnostics.py
```

This builds the current compiler and a temporary checkout of
[`dtk1/Assignment-1`](https://github.com/dtk1/Assignment-1) at revision
`d5be67446d7bcddf755827c63c38c33f48d87c52`. It runs the same ten inputs through both
versions with `--validate` and writes the inputs, exit statuses, and captured
output to [`compaison_assign1.md`](compaison_assign1.md).

## Compiler Tests

```bash
cargo check -p rwetac
cargo test -p rwetac --test file_tests
cargo test -p rwetac --test record_typecheck
INSTA_UPDATE=no cargo test -p rwetac
```

The last command runs the compiler suite with snapshot updates disabled.

## Project Layout

```text
rwetac/                       Eta compiler and compiler tests
  src/diagnostics.rs          Diagnostic model and terminal renderer
  src/lexer.rs                Token stream and automatic semicolon insertion
  src/parser.rs               Parsing, recovery, and parser diagnostics
  src/typecheck.rs            Type checking and structured type diagnostics
  src/compile.rs              Compilation driver and error reporting
runtime/                      WebAssembly execution harness and tests
scripts/check_diagnostics.py  Ten-case diagnostic smoke checks
scripts/compare_diagnostics.py  Pinned baseline comparison
broken-*.eta                  Diagnostic stress-test inputs
valid-*.eta                   Valid expression and loop regression inputs
diagnostics-after.txt         Captured diagnostic-check results
compaison_assign1.md           Actual before-and-after output
assignment2_doc.pdf            Supplemental implementation notes
docs/assignment2-writeup.md   Design, evaluation, and limitations
examples/                    Inherited Assignment 1 loop examples
run_examples.sh              Runner for the six inherited examples
```

</details>
