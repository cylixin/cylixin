---
name: Bug Report
about: Report a reproducible bug in Cylixin
title: "[BUG] "
labels: bug
assignees: ''

---

**Describe the bug**
A clear and concise description of what the bug is.

**Program that reproduces it**
The smallest `.cyx` program you can find that shows the problem:

```cylixin
// paste your program here
```

**Command you ran**
For example: `./target/release/cylixin build bug.cyx && ./bug`

**What happened**
The full output, including any compiler error, panic message or crash.

**What you expected**
What you expected to happen instead.

**Environment**
 - OS: [e.g. Ubuntu 22.04, macOS 14]
 - Cylixin version: [output of `cylixin version`, or the commit you built from]
 - LLVM and clang versions: [output of `llvm-config-15 --version` and `clang --version`]

**Additional context**
Anything else that might help, such as whether it worked in an earlier version.
