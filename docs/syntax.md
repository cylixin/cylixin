# Cylixin Syntax Reference

## Introduction

This document describes the syntax Cylixin's lexer, parser, and code generator actually support today, based on the current state of `cylixin_compiler`. Cylixin is still pre-alpha, so some constructs compile but don't yet behave as designed, and some programs that should be rejected are accepted. Those are called out under [Known Limitations](#known-limitations) rather than presented as if they worked end to end.

Cylixin uses `then` to open blocks and explicit, block-specific keywords (`endif`, `endfor`, `endwhile`, `endfun`, `endswitch`) to close them, so structure stays clear without relying on indentation. Function calls are prefixed with `@`. A conditional early-exit feature (`when`) can be attached to most of these terminators; see [Conditional Block Termination](#conditional-block-termination).

Every example in this document compiles with the current compiler. Where an example is only a fragment, it assumes the variables it uses were declared earlier.

## Lexical Structure

### Identifiers

```cylixin
myVariable
userCount
calculate_area
```

* Identifiers contain letters (`a` to `z`, `A` to `Z`), digits (`0` to `9`), and underscores (`_`).
* They cannot start with a digit.
* Cylixin is **case-sensitive**: `myVariable` and `MyVariable` are different identifiers.

### Keywords

The current lexer reserves the following words:

`let`, `var`, `const`, `int`, `long`, `float`, `string`, `char`, `bool`, `set`, `dic`, `arr`, `null`, `if`, `else`, `elif`, `switch`, `case`, `default`, `then`, `when`, `for`, `from`, `to`, `while`, `break`, `continue`, `fun`, `return`, `endif`, `endfor`, `endwhile`, `endfun`, `endswitch`, `true`, `false`, `empty`, `read`, `write`, `writeln`.

Note the string type keyword is `string`, not `strg`.

### Operators

```cylixin
let sum = 5 + 3;          // '+' addition
if sum > 7 then           // '>' greater-than comparison
    @writeln("Big");
endif
```

* **Arithmetic:** `+`, `-`, `*`, `/`, `%`, `**` (exponentiation, right-associative)
* **Comparison:** `==`, `===` (strict, meaning both value and type must match), `!=`, `>`, `<`, `>=`, `<=`
* **Logical:** `&&`, `||`, `!`
* **Assignment:** `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `**=`
* **Bitwise:** `&`, `|`, `<<`, `>>`

Not every operator works on every type yet. For example, `==` doesn't work on strings or bools, and `&&`/`||` evaluate both sides. See [Known Limitations](#known-limitations).

Precedence, from lowest to highest: `||`, then `&&`, then `|`, then `&`, then equality (`==`, `===`, `!=`), then comparison (`<`, `>`, `<=`, `>=`), then bitwise shifts (`<<`, `>>`), then additive (`+`, `-`), then multiplicative (`*`, `/`, `%`), then `**`, then unary (`!`, `-`), then calls/indexing, then primary expressions.

#### Delimiters and Special Symbols

* `(` `)`: grouping and function-call argument lists
* `{` `}`: set and dictionary literals
* `[` `]`: array literals and indexing
* `,`: separating list/argument elements
* `;`: terminating statements
* `:`: type annotations, dictionary key/value separation, and loop labels
* `@`: prefixes every function call, including the built-ins `@write`, `@writeln` and `@read`. Writing `write(...)` without the `@` is a parse error.

### Literals

```cylixin
let integerValue = 10;          // Integer
let longValue = 1234567890L;    // Long (L or l suffix)
let piValue = 3.14;             // Float
let truth = true;               // Bool
let initial = 'A';              // Char
let message = "Hello";          // String
let nothing = null;             // Null
let mySet: set<int> = {1, 2, 3};
let config: dic<int, string> = {1: "value"};
let myNumbers: arr<int> = [1, 2, 3];
let zero: int = empty;          // the zero/default value of the declared type
```

* **Integers / Longs:** whole numbers; a trailing `L`/`l` marks a long literal. Both are 64-bit.
* **Floats:** numbers with a decimal point (64-bit).
* **Booleans:** `true` or `false`.
* **Characters:** a single character in single quotes. Supported escapes: `\n`, `\t`, `\r`, `\'`, `\\`, `\0`.
* **Strings:** double-quoted text. Supported escapes: `\n`, `\t`, `\r`, `\"`, `\\`, `\0`.
* **Null:** the `null` keyword.
* **Sets:** `{ ... }` with comma-separated values and no `:`, giving a set of unique items.
* **Dictionaries:** `{ ... }` with `key: value` pairs.
* **Arrays:** `[ ... ]`, an ordered, comma-separated collection.
* **`empty`:** the zero or default value of the declared type: `0` for numbers, `false` for `bool`, `""` for `string`, `'\0'` for `char`, and an empty array, set or dictionary for containers. It needs a type annotation to know which type to produce.

An empty `{}` is parsed as an empty set literal.

### Comments

```cylixin
// Single-line comment

/*
Multi-line
comment.
*/
```

### Whitespace

Whitespace is for readability only. Indentation carries no syntactic meaning; `then` and the `end[element]` keywords define block boundaries instead.

## Statements

### Variable Declaration

```cylixin
var globalName: string = "Cylixin";
let localCount: int = 0;
const PI_VALUE: float = 3.14159;

var score = 0;       // type inference, no annotation needed
let greeting = "Hi"; // type inference works here too
```

* `var`, `let` and `const` all declare a variable. **Today they behave identically:** every variable is visible from its declaration to the end of the enclosing block (a variable declared inside an `if` or a loop isn't visible after it), and `const` is not yet enforced, so a `const` can still be reassigned (see [#11](https://github.com/cylixin/cylixin/issues/11)).
* A colon followed by a type name (`int`, `long`, `float`, `char`, `string`, `bool`, `set`, `dic`, `arr`) explicitly annotates the type. Annotations are optional, since the compiler falls back to inference when one is omitted, but they're recommended for clarity. `@read` and `empty` need one.
* Container types take generic arguments in `< >`: `arr<int>`, `set<int>`, and `dic<KeyType, ValueType>`, for example `dic<string, int>`. If you write only one argument (`dic<int>`), the value type defaults to `int`, so non-integer values come back as garbage; always give both.

### Assignment

```cylixin
count = 0;
message = "Hello";
counter += 1; // shorthand for counter = counter + 1
```

Array elements can be assigned through indexing:

```cylixin
nums[2] = 99;
nums[0] += 5;
```

### Control Flow

#### If / Elif / Else

```cylixin
let temperature = 20;
if temperature > 25 then
    @writeln("It's hot!");
elif temperature > 15 then
    @writeln("It's warm.");
else
    @writeln("It's cool.");
endif
```

`if` and each `elif` take a condition followed by `then`. `else` does **not** take its own `then`; it goes straight into its block. The whole chain closes with a single `endif`.

#### For Loops

Cylixin currently supports two `for` forms.

**Range form**, written `for <var> from <start> to <end> then ... endfor`. The loop variable is declared by the loop, counts up by 1, and the end value is **exclusive**, so this prints 0 to 4:

```cylixin
for i from 0 to 5 then
    @writeln("Count: ", i);
endfor
```

**C-style form**, written `for <var> = <init>; <condition>; <var> <op> <update> then ... endfor`. Unlike the range form, this doesn't declare the loop variable, so declare it first:

```cylixin
var i: int = 0;
for i = 0; i < 5; i += 1 then
    @writeln("Count: ", i);
endfor
```

Both forms accept an optional label (see below) and an optional `endfor when` clause.

#### While Loops

```cylixin
var finished: bool = false;
while !finished then
    finished = true;
endwhile
```

#### Switch / Case

`switch` evaluates its expression once and selects one matching `case`. Case
values must be compile-time integer-like constants (`int`, `long`, `char`, or
`bool`) with the same type as the switch expression. Cases do not fall through;
they leave the switch after their body. `break;` can leave a case early, and
`default` is optional.

```cylixin
switch command then
    case 1 then
        @writeln("start");
        break;
    case 2, 3 then
        @writeln("stop or pause");
        break;
    default then
        @writeln("unknown command");
endswitch
```

#### Labels, Break, and Continue

A label is an identifier followed by `:`, written **right after** the `for` or `while` keyword. `break` exits the loop, and `continue` skips to the next iteration (running the step/update logic for `for` loops). Both can be used with or without a label:

```cylixin
for outer: i from 0 to 5 then
    for inner: j from 0 to 5 then
        if j == 2 then
            continue inner; // skips to the next j iteration
        endif
        if i == 3 then
            break outer; // exits the outer loop
        endif
    endfor
endfor
```

For a `while` loop, the label goes before the condition: `while processing: !finished then`.

Both `break` and `continue` require a terminating `;`. A plain `break;` also leaves a `switch` case.

#### Conditional Block Termination

`if`, `for`, and `while` blocks can be followed by a `when` clause after their terminator, giving an early-exit path attached to the syntactic end of the block:

```
end[element] when (condition): value;
```

* `end[element]` is `endif`, `endfor`, or `endwhile`.
* `(condition)` is a boolean expression.
* `value` is a required expression (there is no bare form without a value), and the clause ends with `;`.

**Current behavior:** if `condition` evaluates to `true`, execution **returns `value` from the enclosing function immediately**, regardless of whether the clause is attached to `endif`, `endfor`, or `endwhile`. If `condition` is `false`, execution simply falls through to the statement after the block, as normal.

```cylixin
fun scanForNegative(a: int, b: int, c: int): int then
    if a < 0 then
        @writeln("a is negative");
    endif when (a < 0): -1; // early-returns -1 from scanForNegative if a is negative

    if b < 0 then
        @writeln("b is negative");
    endif when (b < 0): -1;

    return 0;
endfun
```

This differs from the original design intent, where an `endfor when`/`endwhile when` was meant to behave like a labelled `break`, and only `endfun when` was meant to return from the function. See [Known Limitations](#known-limitations) for where the two currently diverge, and use this feature with that in mind until the semantics are unified.

### Function Definition

```cylixin
fun add(a: int, b: int): int then
    let sum = a + b;
    return sum;
endfun

fun greet(name: string): string then
    return "Hello, " + name;
endfun

fun noReturn(val: int) then // no return type: the function returns nothing
    @writeln("Value received: ", val);
endfun

let result = @add(10, 5);
```

Functions are declared with `fun`, a name, a parenthesized, comma-separated parameter list (each parameter requires a `: type` annotation), and an optional `: returnType` after the closing parenthesis. The body runs from `then` to `endfun`. Calls are always `@`-prefixed. Functions must be declared at the top level, but can be called before their declaration.

An `endfun when (cond): value;` clause may appear immediately after `endfun`. It only runs if execution reaches the end of the body **without** hitting a `return`. Then, if `cond` is true, the function returns `value`:

```cylixin
fun safeDivide(a: int, b: int): int then
    if b != 0 then
        return a / b;
    endif
endfun when (b == 0): -1;  // dividing by zero returns -1

@writeln(@safeDivide(10, 2)); // 5
@writeln(@safeDivide(1, 0));  // -1
```

#### Return

```cylixin
fun isEven(number: int): bool then
    return number % 2 == 0;
endfun

fun firstNegative(nums: arr<int>, count: int): int then
    for i from 0 to count then
        if nums[i] < 0 then
            return i; // leaves the function immediately
        endif
    endfor
    return -1;
endfun
```

`return;` with no expression returns from a function that has no return type.

A function whose return type isn't `int` must end with a `return` as the last statement of its body. Returning from both branches of an `if`/`else` isn't enough yet ([#5](https://github.com/cylixin/cylixin/issues/5)).

### I/O (Printing and Input)

```cylixin
// Input (type-directed)
let age: int     = @read("Enter age: ");
let name: string = @read("Name: ");
let gpa: float   = @read("GPA: ");
let ok: bool     = @read("Continue? ");
let ch: char     = @read("Press key: ");

// Printing
@write("Welcome to Cylixin!");
@writeln("Hello, ", name); // writeln appends a newline
@writeln("Name: " + name); // string concatenation with '+'
```

`write`/`writeln` and `read` are built-in functions, called like any other with `@`.

**Printing:** `@write`/`@writeln` take one or more arguments and print them one after another, with no separator between them. `@writeln` adds a newline at the end. They render `int` and `long` values as numbers, `float` with six decimal places (`3.140000`), `bool` as `1` or `0`, `char` and `string` as text, and arrays, sets and dictionaries as `[1, 2, 3]`, `{1, 2, 3}` and `{1: 100, 2: 200}`. Sets and dictionaries print in hash order, not insertion order.

**Input:** `@read("prompt")` displays a prompt and waits for user input from standard in. The function it calls internally is determined by the **expected type** (the variable's type annotation). If the user enters invalid input for the type (e.g. typing "hello" for an `int`), the runtime prints an error and re-prompts automatically without crashing. The prompt string argument is required.

## Expressions

```cylixin
let calculation = (5 * 2) + 1;
let comparison = age >= 18;
let logicalResult = true && false;
let greeting = @greet("World");
let first = nums[0];
```

Expressions appear in assignments, conditions, function arguments, and indexing.

## Known Limitations

These are gaps between the language as designed and the language as currently implemented in `cylixin_compiler`. They're listed here so contributors and early adopters aren't surprised by them, and most have an open issue that's a good place to contribute:

* **`when` clause semantics are not yet unified across block types.** Today, `endif when`, `endfor when`, and `endwhile when` all compile to the same thing: an early `return value` from the enclosing function. The originally intended behavior, where `endfor`/`endwhile when` acted like a conditional labelled `break` and only `endfun when` returned from the function, has not been implemented yet.
* **Types are only partly checked.** Type annotations aren't checked against the value ([#2](https://github.com/cylixin/cylixin/issues/2)), nor are argument types ([#3](https://github.com/cylixin/cylixin/issues/3)). Mixing `int` and `float` in one expression crashes the compiler ([#1](https://github.com/cylixin/cylixin/issues/1)), and a function whose declared return type isn't `int` must end with a `return` as its last statement ([#5](https://github.com/cylixin/cylixin/issues/5)).
* **Operators:** `==`/`!=` don't work on strings or bools, and floats lack `<=`, `>=` and `!=` ([#6](https://github.com/cylixin/cylixin/issues/6)). `&&` and `||` always evaluate both sides ([#7](https://github.com/cylixin/cylixin/issues/7)).
* **Variables:** `const` can be reassigned ([#11](https://github.com/cylixin/cylixin/issues/11)). Redeclaring a name inside a block overwrites the outer variable ([#12](https://github.com/cylixin/cylixin/issues/12)). Functions can't read top-level variables ([#4](https://github.com/cylixin/cylixin/issues/4)). Declaring a variable inside a loop that runs many times can overflow the stack ([#8](https://github.com/cylixin/cylixin/issues/8)).
* **Runtime safety:** array indexes aren't bounds-checked ([#9](https://github.com/cylixin/cylixin/issues/9)), and integer division by zero crashes ([#10](https://github.com/cylixin/cylixin/issues/10)).
* **Collections:** string keys in dictionaries and sets are compared by pointer, not by contents ([#13](https://github.com/cylixin/cylixin/issues/13)). Arrays have a fixed size, with no `@len` or `@push` yet ([#25](https://github.com/cylixin/cylixin/issues/25)).
* **Memory** allocated for strings and collections is never freed ([#26](https://github.com/cylixin/cylixin/issues/26)).

The full list is in the [issue tracker](https://github.com/cylixin/cylixin/issues?q=is%3Aissue+is%3Aopen+label%3Abug). If you're picking up any of these, comment `/assign-me` on the issue first, per [CONTRIBUTING.md](../CONTRIBUTING.md), so effort doesn't get duplicated.
