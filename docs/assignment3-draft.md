# Assignment 3 — Available Expressions and CSE

### Objective

The goal is to avoid repeating arithmetic, even across basic blocks. Available Expressions shows which calculations have already been performed on every path. Common Subexpression Elimination (CSE) reuses the result when it can prove that a variable still holds it.

### Available Expressions

This forward must analysis reuses the compiler's control-flow graph and solver. Entry starts with no available expressions. Other reachable blocks start with all eligible expressions in the function. At a join, intersection keeps only expressions common to all reachable incoming paths.

A supported computation adds its expression (GEN). Writing to a variable removes expressions that use it (KILL). Applying KILL after GEN handles `a = a + b`: the result used the old `a`. The solver repeats until the sets stop changing, including around loops.

### Common Subexpression Elimination

CSE checks the available expressions before each candidate instruction. A second analysis tracks which variable holds each result. A write to either operand or to the holder invalidates the pair. At a join, the same pair must hold on every reachable incoming path. CSE then replaces the arithmetic with a typed copy if the holder differs from the destination.

In `02_cross_block.eta`, block 4 computes `tmp.2 : i64 = a.0 + b.1`. Block 2 starts with `{a.0 + b.1}`, and CSE replaces `tmp.3 : i64 = a.0 + b.1` with `tmp.3 : i64 = tmp.2`.

### Modified files

- `rwetac/src/opt/available_expressions.rs`: analyses, CSE, and tests.
- `rwetac/src/opt/mod.rs`: module declaration.
- `rwetac/src/opt/facts.rs`: Available Expressions display.
- `rwetac/src/opt/optimizer.rs`: CSE pass dispatch.
- `rwetac/src/setting.rs`: CLI names and default pipeline.
- `examples/assignment3/`: five Eta examples and the comparison.

### Testing and results

All 15 runs matched the expected results across the class compiler, Assignment 3 without CSE, and Assignment 3 with CSE alone. The workspace build passed; tests recorded 168 passes, 0 failures, and 2 ignored doctests. All 10 Assignment 2 diagnostic checks passed. See [comparison.md](../examples/assignment3/comparison.md) for the exact revision, commands, and evidence.

### Limitations

The pass supports ordered `I64` addition, subtraction, and multiplication over eligible locals, parameters, temporaries, and `I64` constants. It excludes memory, globals, and the stack pointer. It does not infer holders through copies and keeps a computation if no safe holder is known.

### Lessons learned

The branch-merge example shows that an expression can be available even when
no single variable is known to hold its result on both paths. The cross-block
example shows why the WTAC itself matters: replacing arithmetic with a copy
can leave the total instruction count unchanged.

### AI usage

AI assistance covered implementation guidance, translation of the CSE conditions
into Rust, CLI integration, example preparation, verification, and documentation.
