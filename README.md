<div align="center">

# Cylixin

[![CI](https://github.com/cylixin/cylixin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/cylixin/cylixin/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Status: Early Development](https://img.shields.io/badge/status-early%20development-orange.svg)](#project-status)

**A statically-typed, explicit-syntax programming language, compiled to native code via LLVM.**

[Syntax Reference](docs/syntax.md) · [Design Principles](docs/design_principles.md) · [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md)

</div>

---

## What is Cylixin?

Cylixin is a programming language with a deliberately explicit syntax: blocks are opened with `then` and closed with type-specific terminators (`endif`, `endfor`, `endwhile`, `endfun`), function calls are prefixed with `@`, and every variable can be given an explicit type annotation. The goal is code whose structure is unambiguous at a glance, without relying on indentation.

The `cylixin_compiler` in this repository takes Cylixin source, lexes and parses it into an AST, checks it, and generates LLVM IR, which is then compiled and linked into a native executable with `clang`. This is a from-scratch compiler front-end and backend written in Rust, using [`inkwell`](https://github.com/TheDan64/inkwell) as the LLVM binding.

For the philosophy behind these design choices, see [Design Principles](docs/design_principles.md).

## Project Status

Cylixin is **pre-alpha**. There is no package manager and no standard library beyond `write`/`writeln` and `@read`, and there's no installable release yet: you build the compiler from source and invoke it directly. That said, the core pipeline is functional today:

| Stage | Status |
|---|---|
| Lexer | ✅ Working |
| Parser → AST | ✅ Working |
| Semantic analysis | 🚧 Partial: catches undefined names, wrong argument counts and types, and misplaced `break`/`return`, but most other type checks are still missing |
| LLVM IR codegen | ✅ Working for ints, longs, floats, bools, chars, strings, arrays, sets, dicts and functions, with [known bugs](https://github.com/cylixin/cylixin/issues?q=is%3Aissue+is%3Aopen+label%3Abug) |
| Native compilation | ✅ Working, via `clang` on the emitted `.ll` file |
| Standard library | 🚧 `write` / `writeln` and `@read` |
| Package manager | 📋 Planned, not started |

See [Architecture](docs/architecture.md) for how the pieces fit together, and [Syntax Reference](docs/syntax.md) for exactly what the language supports right now, including its [Known Limitations](docs/syntax.md#known-limitations).

## A Taste of Cylixin

```cylixin
fun add(a: int, b: int): int then
    return a + b;
endfun

var result: int = @add(3, 7);
@writeln(result);

var total: int = 0;
for i from 0 to 5 then
    total += i;
endfor

if total > 5 then
    @writeln("Sum is big!");
elif total > 3 then
    @writeln("Sum is medium.");
else
    @writeln("Sum is small.");
endif

var nums: arr<int> = [10, 20, 30];
nums[1] = 99;
@writeln(nums[1]);
```

More constructs (labelled loops, `switch`, the `endif when` / `endfor when` conditional-exit feature, sets, dictionaries, keyboard input with `@read`, and more) are covered in the [Syntax Reference](docs/syntax.md).

## Getting Started

### Prerequisites

* [Rust](https://www.rust-lang.org/tools/install) (stable toolchain, 2021 edition)
* LLVM 15 development libraries (the `llvm15-0` feature of `inkwell` is pinned in `Cargo.toml`)
* `clang`, which `cylixin build` calls to compile the emitted LLVM IR and link it with `runtime.c`. CI tests clang 14 and clang 18, and any version from 14 up should work. To use a clang other than the one on your `PATH`, set `CYLIXIN_CC`, for example `CYLIXIN_CC=clang-18`.

On Ubuntu 22.04, which is what CI uses:

```bash
sudo apt-get install llvm-15-dev libzstd-dev zlib1g-dev clang
```

### Build the compiler

```bash
git clone https://github.com/cylixin/cylixin.git
cd cylixin/cylixin_compiler
cargo build --release
```

### Run it

Cylixin provides a command-line interface (CLI) for compiling source files, emitting LLVM IR, and checking the compiler version.

After building the compiler with `cargo build --release`, the executable is located at `target/release/cylixin` inside `cylixin_compiler/`.

To put `cylixin` on your `PATH` instead, run `cargo install --path .` from `cylixin_compiler/`. The C runtime is built into the binary, so the installed command works from any directory.

To compile a `.cyx` source file, run:

```bash
./target/release/cylixin build code_examples/demo.cyx
```

This produces a native executable named `demo`. To run it:

```bash
./demo
```

You can optionally specify the output executable name:

```bash
./target/release/cylixin build code_examples/demo.cyx -o out
```

To emit LLVM IR:

```bash
./target/release/cylixin emit code_examples/demo.cyx
```

To check the compiler version:

```bash
./target/release/cylixin version
```

Replace `code_examples/demo.cyx` with the path to your Cylixin source file.

## Repository Layout

```
cylixin/
├── cylixin_compiler/        # The compiler (Rust)
│   ├── src/
│   │   ├── lexer/           # Source text to tokens
│   │   ├── ast/             # AST node definitions
│   │   ├── parser/          # Tokens to AST
│   │   ├── semantic/        # Semantic analysis
│   │   ├── codegen/         # AST to LLVM IR (via inkwell)
│   │   └── main.rs          # CLI entry point
│   ├── code_examples/       # Example .cyx programs (CI builds all of them)
│   └── runtime.c            # C runtime (sets, dicts, printing, @read), built into the compiler and linked by cylixin build
├── .github/
│   ├── workflows/           # CI checks and the /assign-me issue command
│   ├── scripts/             # Scripts those workflows run
│   └── ISSUE_TEMPLATE/      # Bug report and feature request templates
├── docs/
│   ├── design_principles.md
│   ├── syntax.md
│   └── architecture.md
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
└── LICENSE
```

## Contributing

Contributions are very welcome, especially given how early-stage this project is: there's a lot of surface area to help with, from closing gaps in the type system to writing the first standard library modules. Please see [CONTRIBUTING.md](CONTRIBUTING.md) for how to get involved, and open an issue before starting on anything substantial so we can align on direction.

## Community

* [GitHub Discussions](https://github.com/cylixin/cylixin/discussions) for questions and ideas
* [Instagram](https://www.instagram.com/cylixin)
* [GitHub](https://github.com/cylixin)

## License

Cylixin is licensed under the [MIT License](LICENSE).
