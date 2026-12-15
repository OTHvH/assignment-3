# Assignment 3: class compiler vs. CSE

- Class compiler: an unmodified checkout of [XFabian/compiler-construction-unitn](https://github.com/XFabian/compiler-construction-unitn) at `481c76695d14bd3b94d657327c18520f4ed19368`, the upstream HEAD at verification time. No course-pinned revision was found in the local materials.
- Assignment 3 was tested on branch `assignment-3` with the assignment changes applied to Assignment 2 baseline `fd1bf42e7c6ae6e8cb08d2738b794ca61946d7c2`.
- The class compiler's `--report-passes` listed `cp, copy, cf, dce, ptr, stl`. `--passes cse` returned ``unknown pass `cse` `` (exit 1). `--facts available` returned `invalid value 'available' for '--facts <ANALYSIS>'` with `[possible values: reaching, liveness]` (exit 2).

## Results

All three columns were compiled and executed separately using the same Wasm runtime. Arithmetic counts are static `i64` `+`, `-`, and `*` instructions in the post-pipeline WTAC. The class and A3 empty-pipeline WTAC files were byte-identical for all five examples.

| Example | Expected | Class result | A3 empty result | A3 CSE result | Arithmetic: class / empty / CSE | Replaced |
|---|---:|---:|---:|---:|---:|---:|
| `01_repeated.eta` | 24 | 24 | 24 | 24 | 4 / 4 / 3 | 1 |
| `02_cross_block.eta` | 48 | 48 | 48 | 48 | 6 / 6 / 5 | 1 |
| `03_branch_merge.eta` | 86 | 86 | 86 | 86 | 12 / 12 / 12 | 0 |
| `04_reassignment.eta` | 39 | 39 | 39 | 39 | 10 / 10 / 9 | 1 |
| `05_loop.eta` | 79 | 79 | 79 | 79 | 9 / 9 / 8 | 1 |

| Example | A3 Available Expressions facts (pre-pass) | Actual WTAC: empty pipeline → CSE |
|---|---|---|
| Repeated | Block 2: after `2003`, `{a.0 + b.1}` already holds before `2005`. | `tmp.3 : i64 = a.0 + b.1` → `tmp.3 : i64 = tmp.2`. The first add stays. |
| Cross-block | Block 4 computes the sum at `4003`; block 2 begins with `{a.0 + b.1}`. | In block 2 at `2001`, `tmp.3 : i64 = a.0 + b.1` → `tmp.3 : i64 = tmp.2` (from block 4). |
| Branch merge | `both_paths` block 1 joins blocks 7 and 2 with `{a.0 + b.1}`, but their binary results are in `tmp.4` and `tmp.2`. `one_path` block 1 starts with `{}`. | Both joins keep their additions: `tmp.7 : i64 = a.0 + b.1` and `tmp.16 : i64 = a.4 + b.5`. The pass does not infer a holder through copies to `x`. |
| Reassignment | `change_operand`: after `2007: a.0 : i64 = tmp.4`, the set is `{}`. `change_result`: after `2007: x.5 : i64 = tmp.11`, the set still contains `{a.3 + b.4, a.3 - b.4}`. | `tmp.5 : i64 = a.0 + b.1` stays. `tmp.12 : i64 = a.3 + b.4` → `tmp.12 : i64 = tmp.9`. The original calculation's WTAC temporary survives even though the source variable `x` was overwritten. Actual holder overwrite is covered separately by the existing WTAC unit test. |
| Loop | Header block 2 joins preheader block 5 and back edge 6 with `{a.0 + b.1}`. `a.0 + i.3` is absent after `6013` writes `i.3`. | In block 6, `tmp.5 : i64 = a.0 + b.1` → `tmp.5 : i64 = tmp.2` (from block 4). `tmp.6 : i64 = a.0 + i.3` stays. `fixpoint(cse)` gave identical WTAC and returned 79. |

CSE keeps operand order and handles only the implemented `i64` arithmetic scope. It needs one proven holder on all reachable paths and does not infer holders from copies. An arithmetic-to-copy replacement need not reduce total WTAC instruction count.

## Reproduce (PowerShell, from the Assignment 3 root)

```powershell
$a3 = (Get-Location).Path
$work = Join-Path ([IO.Path]::GetTempPath()) ('assignment3-' + [guid]::NewGuid())
New-Item -ItemType Directory $work | Out-Null
$class = Join-Path $work 'class-src'
git clone https://github.com/XFabian/compiler-construction-unitn $class
git -C $class switch --detach 481c76695d14bd3b94d657327c18520f4ed19368
cargo build --locked -p rwetac --manifest-path "$class\Cargo.toml"
$env:INSTA_UPDATE = 'no'
cargo build --workspace
cargo test --workspace
$baseCC = "$class\target\debug\rwetac.exe"
$cc = "$a3\target\debug\rwetac.exe"
$run = "$a3\target\debug\runtime.exe"
& $baseCC --help
& $baseCC --report-passes
foreach ($mode in 'class','empty','cse','facts') {
    $dir = Join-Path $work $mode
    New-Item -ItemType Directory $dir | Out-Null
    Copy-Item "$a3\examples\assignment3\*.eta" $dir
    foreach ($eta in Get-ChildItem $dir -Filter *.eta) {
        $src = $eta.FullName
        switch ($mode) {
            'class' { & $baseCC --passes= --dump $src }
            'empty' { & $cc --passes= --dump $src }
            'cse'   { & $cc --passes=cse --dump $src }
            'facts' { & $cc --facts available --facts-all --dump $src }
        }
        if ($LASTEXITCODE) { throw "Compile failed: $mode/$src" }
        if ($mode -ne 'facts') {
            & $run ([IO.Path]::ChangeExtension($src, 'wat'))
            if ($LASTEXITCODE) { throw "Runtime failed: $mode/$src" }
            $post = Join-Path $dir "$($eta.BaseName)_debug\$($eta.BaseName)_opt.debug.wtac"
            "Arithmetic: $(@(Select-String -LiteralPath $post -Pattern ': i64 = \S+ (\+|-|\*) \S+\s*$').Count)"
        }
    }
}
& $baseCC --facts available "$work\class\01_repeated.eta"
& $baseCC --passes cse "$work\class\01_repeated.eta"
New-Item -ItemType Directory "$work\fixpoint" | Out-Null
Copy-Item "$a3\examples\assignment3\05_loop.eta" "$work\fixpoint"
& $cc --passes 'fixpoint(cse)' --dump "$work\fixpoint\05_loop.eta"
& $run "$work\fixpoint\05_loop.wat"
```

Read `*_opt.debug.wtac` in each program's `_debug` directory for post-pipeline WTAC and `*.available.facts` under the `facts` run. Workspace verification: **168 passed, 0 failed, 2 ignored doctests**, with `INSTA_UPDATE=no`.
