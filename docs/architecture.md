# Compiler Architecture

This document walks through how `cylixin_compiler` turns Cylixin source text into a native executable, and where in the codebase each stage lives. It's aimed at contributors getting oriented in the code, not at Cylixin *users*. For the language itself, see the [Syntax Reference](syntax.md).

## Pipeline Overview

```
source text
    |
    ▼
┌───────┐  Vec<Token>  ┌────────┐  Program (AST) ┌──────────┐  AST (checked)┌─────────┐  LLVM IR ┌───────┐
│ Lexer │ ───────────► │ Parser │ ─────────────► │ Semantic │ ────────────► │ Codegen │ ───────► │ clang │ ──► native binary
└───────┘              └────────┘                └──────────┘               └─────────┘          └───────┘
src/lexer/             src/parser/               src/semantic/              src/codegen/
```

`src/main.rs` implements a CLI that reads `.cyx` files, drives the lexer, parser, semantic check and codegen, prints progress, writes the result to a `.ll` file, and calls `clang` (or `$CYLIXIN_CC`) to link the final executable. It passes `-mllvm -opaque-pointers` only to clang 14, which needs it to read LLVM 15's `ptr` type; clang 17 and newer reject the flag.

## Lexer (`src/lexer/`)

* `token.rs` defines `TokenKind` (every literal, keyword, operator, and delimiter Cylixin recognizes) and `Token`/`Span` for attaching line/column info to each token.
* `lexer.rs` implements `Lexer`, which walks the source character by character and produces a `Vec<Token>`, resolving identifiers against `TokenKind::from_keyword` to distinguish reserved words from user identifiers.

## AST (`src/ast/mod.rs`)

A single file defines the whole tree: `CyType` for type annotations, `Expr` for expressions (literals, binary/unary ops, calls, indexing, collection literals), and `Stmt` for statements (`VarDecl`, `Assign`, `If`, `Switch`, `ForRange`, `ForC`, `While`, `FunDecl`, `Return`, `Break`, `Continue`, `ExprStmt`). `EndWhen` captures the `when (condition): value` clause attached to `If`/`ForRange`/`ForC`/`While`/`FunDecl`. See the [Syntax Reference's Known Limitations](syntax.md#known-limitations) for how this is currently wired up in codegen versus how it's intended to work.

## Parser (`src/parser/parser.rs`)

A hand-written recursive-descent parser over the token stream, with a `ParseError` enum (`UnexpectedToken`, `UnexpectedEof`) carrying line/column info for diagnostics. Expression parsing uses precedence climbing (`parse_binary_from`), with `peek_binary_op` as the single source of truth for operator precedence. See [Syntax Reference](syntax.md#operators) for the resulting table. Statement parsing dispatches on the leading token in `parse_statement`.

## Semantic Analysis (`src/semantic/mod.rs`)

`Checker` walks the AST once before codegen, with a scope stack, and collects every error instead of stopping at the first. It reports undefined variables and functions, wrong argument counts and argument types, `break`/`continue`/`return` in the wrong place, and switch cases that aren't matching constants. Its type checks are best-effort (`infer_type` only understands literals and annotated variables), so most type errors still reach codegen; see [#24](https://github.com/cylixin/cylixin/issues/24). It doesn't change the AST: codegen receives the same `Program` the parser produced.

## Codegen (`src/codegen/`)

* `compiler.rs` defines `Compiler<'ctx>`, wrapping an `inkwell::context::Context`, `Module`, and `Builder`. `compile()` walks the `Program`, first declaring all function signatures (so forward references between functions work), then emitting bodies. `compile_stmt` dispatches per `Stmt` variant; `compile_end_when` implements the current (function-level early-return) semantics of the `when` clause described in the syntax reference.
* `expressions.rs` handles `Expr` compilation: arithmetic and comparison ops on ints/longs/floats, string concatenation via calls into libc (`strlen`, `malloc`, `strcpy`/`strcat`, declared as external functions in the module), array/set/dict literals and indexing, and `compile_call`, which special-cases `write`/`writeln` (built on `printf`, or on the runtime's printers for containers) and `read` (which picks a runtime reader from the target variable's type), and otherwise dispatches to user-defined functions registered during signature declaration.

`runtime.c` is a small C runtime that's compiled and linked alongside the generated LLVM IR rather than reimplemented in IR. It provides the hash tables behind sets and dictionaries (`cy_dict_*`/`cy_set_*`, open addressing with linear probing over `int64_t` keys/values), the container printers (`cy_arr_print`, `cy_set_print`, `cy_dict_print`), and the `@read` input functions (`cy_read_int`, `cy_read_float`, `cy_read_str`, `cy_read_bool`, `cy_read_char`). `cylixin build` uses a `runtime.c` next to the source file, next to the executable, in the compiler directory or in the current directory, in that order. If there is none, it falls back to a copy embedded in the binary with `include_str!`, so an installed `cylixin` works anywhere. Edits to `runtime.c` reach the embedded copy only after a rebuild.

## Where to Look for What

| If you want to... | Start in... |
|---|---|
| Add a new keyword or token | `src/lexer/token.rs`, `src/lexer/lexer.rs` |
| Add a new statement or expression form | `src/ast/mod.rs`, then `src/parser/parser.rs` |
| Add or change a compile-time check | `src/semantic/mod.rs` |
| Change how something compiles to LLVM IR | `src/codegen/compiler.rs` or `src/codegen/expressions.rs` |
| Add a runtime-level data structure (beyond set/dict) | `runtime.c`, plus the corresponding `extern "C"` declarations in codegen |
| See the main compiler entry point and CLI commands | `src/main.rs` |
| Add an example program | `code_examples/` (CI builds every file there and runs `demo.cyx`) |

## Known Architectural Gaps
* There's no module or import system, so everything lives in one compilation unit today.
* A semantic-analysis module exists at `src/semantic/mod.rs`. However, type mismatches on assignment and return are not yet implemented (see [#2](https://github.com/cylixin/cylixin/issues/2)).

If you're planning a larger change to any of this, please open an issue first per [CONTRIBUTING.md](../CONTRIBUTING.md).
