//! Semantic analysis pass — walks the AST before codegen and catches
//! common programming mistakes with friendly `line:col: error` messages.
//!
//! First-pass checks (intentionally limited to avoid over-engineering):
//!   1. Undefined variables (reads a name that hasn't been declared).
//!   2. Undefined functions (calls a function that hasn't been declared or is not a builtin).
//!   3. Wrong number or type of arguments to a user-defined function.
//!   4. `break` / `continue` outside a loop.
//!   5. `return` outside a function.
//!
//! Type mismatches on variable declarations, assignments, and `return` are not checked yet (see issue #2).
//!
//! Span information is best-effort: every statement carries no span today,
//! so errors on statements report (0, 0). Expression-level errors inside a
//! named binding do carry a name that appears in the message.

use crate::ast::*;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SemanticError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "semantic error: {}", self.message)
        } else {
            write!(
                f,
                "{}:{}: semantic error: {}",
                self.line, self.column, self.message
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Scope / environment
// ---------------------------------------------------------------------------

/// Per-scope variable: name → declared type (if annotated)
type VarEnv = HashMap<String, Option<CyType>>;

/// Known user function signature
#[derive(Clone)]
struct FunSig {
    params: Vec<Param>,
}

// Names of all built-in functions callable with @
const BUILTINS: &[&str] = &["write", "writeln", "read"];

// ---------------------------------------------------------------------------
// Checker state
// ---------------------------------------------------------------------------

pub struct Checker {
    /// Stack of variable scopes; outermost is index 0.
    scopes: Vec<VarEnv>,
    /// All user-declared functions (first pass collects them all up front).
    functions: HashMap<String, FunSig>,
    /// Errors accumulated during the walk.
    errors: Vec<SemanticError>,
    /// How many loops deep we currently are (for break/continue validation).
    loop_depth: usize,
    switch_depth: usize,
    /// Whether we are inside a function body (for return validation).
    in_function: bool,
    /// Expected return type of the current function, if any.
    expected_return: Option<CyType>,
}

impl Checker {
    pub fn new() -> Self {
        Checker {
            scopes: vec![HashMap::new()],
            functions: HashMap::new(),
            errors: Vec::new(),
            loop_depth: 0,
            switch_depth: 0,
            in_function: false,
            expected_return: None,
        }
    }

    // ------------------------------------------------------------------
    // Public entry point
    // ------------------------------------------------------------------

    /// Run the checker against a parsed program. Returns all accumulated
    /// errors; empty means the program passed the semantic checks.
    pub fn check(mut self, program: &Program) -> Vec<SemanticError> {
        // First pass: collect all function signatures so forward calls work.
        for stmt in &program.body {
            if let Stmt::FunDecl { name, params, .. } = stmt {
                self.functions.insert(
                    name.clone(),
                    FunSig {
                        params: params.clone(),
                    },
                );
            }
        }

        // Second pass: walk every statement.
        for stmt in &program.body {
            self.check_stmt(stmt);
        }

        self.errors
    }

    // ------------------------------------------------------------------
    // Scope helpers
    // ------------------------------------------------------------------

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_var(&mut self, name: &str, ty: Option<CyType>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), ty);
        }
    }

    fn lookup_var(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|s| s.contains_key(name))
    }

    fn var_type(&self, name: &str) -> Option<CyType> {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return ty.clone();
            }
        }
        None
    }

    // ------------------------------------------------------------------
    // Error helpers
    // ------------------------------------------------------------------

    fn error(&mut self, message: impl Into<String>) {
        self.errors.push(SemanticError {
            message: message.into(),
            line: 0,
            column: 0,
        });
    }

    // ------------------------------------------------------------------
    // Statement walker
    // ------------------------------------------------------------------

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::VarDecl {
                name,
                type_ann,
                initialiser,
                ..
            } => {
                // Check the initialiser expression first (before binding the name,
                // so `let x = x;` is caught as undefined on the RHS).
                if let Some(init) = initialiser {
                    self.check_expr(init);
                }
                self.declare_var(name, type_ann.clone());
            }

            Stmt::Assign { target, value, .. } => {
                // Check the assigned value.
                self.check_expr(value);
                // Check that the target variable exists.
                match target {
                    AssignTarget::Ident(name) => {
                        if !self.lookup_var(name) {
                            self.error(format!("assignment to undeclared variable '{}'", name));
                        }
                    }
                    AssignTarget::Index { name, index } => {
                        if !self.lookup_var(name) {
                            self.error(format!("assignment to undeclared variable '{}'", name));
                        }
                        self.check_expr(index);
                    }
                }
            }

            Stmt::If {
                condition,
                then_body,
                elif_arms,
                else_body,
                ..
            } => {
                self.check_expr(condition);
                self.push_scope();
                for s in then_body {
                    self.check_stmt(s);
                }
                self.pop_scope();
                for arm in elif_arms {
                    self.check_expr(&arm.condition);
                    self.push_scope();
                    for s in &arm.body {
                        self.check_stmt(s);
                    }
                    self.pop_scope();
                }
                if let Some(body) = else_body {
                    self.push_scope();
                    for s in body {
                        self.check_stmt(s);
                    }
                    self.pop_scope();
                }
            }

            Stmt::Switch {
                expression,
                cases,
                default,
            } => {
                self.check_expr(expression);
                let switch_type = self.infer_type(expression);
                self.switch_depth += 1;
                for case in cases {
                    for value in &case.values {
                        self.check_expr(value);
                        let case_type = self.infer_type(value);
                        if !Self::is_switch_constant(value) {
                            self.error("switch case value must be a compile-time constant");
                        } else if let (Some(expected), Some(actual)) = (&switch_type, case_type) {
                            if expected != &actual {
                                self.error(format!(
                                    "switch case type {:?} does not match switch expression type {:?}",
                                    actual, expected
                                ));
                            }
                        }
                    }
                    self.push_scope();
                    for s in &case.body {
                        self.check_stmt(s);
                    }
                    self.pop_scope();
                }
                if let Some(body) = default {
                    self.push_scope();
                    for s in body {
                        self.check_stmt(s);
                    }
                    self.pop_scope();
                }
                self.switch_depth -= 1;
            }

            Stmt::ForRange {
                var,
                from,
                to,
                body,
                ..
            } => {
                self.check_expr(from);
                self.check_expr(to);
                self.push_scope();
                self.declare_var(var, Some(CyType::Int));
                self.loop_depth += 1;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth -= 1;
                self.pop_scope();
            }

            Stmt::ForC {
                init,
                cond,
                update,
                body,
                ..
            } => {
                self.push_scope();
                self.check_stmt(init);
                self.check_expr(cond);
                self.loop_depth += 1;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth -= 1;
                self.check_stmt(update);
                self.pop_scope();
            }

            Stmt::While {
                condition, body, ..
            } => {
                self.check_expr(condition);
                self.push_scope();
                self.loop_depth += 1;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth -= 1;
                self.pop_scope();
            }

            Stmt::FunDecl {
                name,
                params,
                return_type,
                body,
                ..
            } => {
                // Save outer function context
                let outer_in_function = self.in_function;
                let outer_expected_return = self.expected_return.clone();
                let outer_loop_depth = self.loop_depth;
                let outer_switch_depth = self.switch_depth;

                self.in_function = true;
                self.expected_return = return_type.clone();
                self.loop_depth = 0; // loops inside a fun start fresh
                self.switch_depth = 0; // switches inside a fun start fresh

                self.push_scope();
                for param in params {
                    self.declare_var(&param.name, Some(param.type_ann.clone()));
                }
                for s in body {
                    self.check_stmt(s);
                }
                self.pop_scope();

                // Restore
                self.in_function = outer_in_function;
                self.expected_return = outer_expected_return;
                self.loop_depth = outer_loop_depth;
                self.switch_depth = outer_switch_depth;

                let _ = name; // name is already registered in the pre-pass
            }

            Stmt::Return(expr) => {
                if !self.in_function {
                    self.error("`return` used outside of a function");
                }
                if let Some(e) = expr {
                    self.check_expr(e);
                }
            }

            Stmt::Break(label) => {
                if self.loop_depth == 0 && self.switch_depth == 0 {
                    match label {
                        Some(l) => self.error(format!("`break {}` used outside of a loop", l)),
                        None => self.error("`break` used outside of a loop"),
                    }
                }
            }

            Stmt::Continue(label) => {
                if self.loop_depth == 0 {
                    match label {
                        Some(l) => self.error(format!("`continue {}` used outside of a loop", l)),
                        None => self.error("`continue` used outside of a loop"),
                    }
                }
            }

            Stmt::ExprStmt(expr) => {
                self.check_expr(expr);
            }
        }
    }

    // ------------------------------------------------------------------
    // Expression walker
    // ------------------------------------------------------------------

    fn check_expr(&mut self, expr: &Expr) {
        match expr {
            // Literals are always fine
            Expr::IntLit(_)
            | Expr::LongLit(_)
            | Expr::FloatLit(_)
            | Expr::StringLit(_)
            | Expr::CharLit(_)
            | Expr::BoolLit(_)
            | Expr::NullLit
            | Expr::EmptyLit => {}

            Expr::Ident(name) => {
                if !self.lookup_var(name) {
                    self.error(format!("undefined variable '{}'", name));
                }
            }

            Expr::BinaryOp { left, right, op } => {
                self.check_expr(left);
                self.check_expr(right);

                // Best-effort: catch obvious type mismatches for arithmetic ops.
                // We only do this when both sides are simple literals or idents
                // where we know the type.
                let lty = self.infer_type(left);
                let rty = self.infer_type(right);
                if let (Some(l), Some(r)) = (lty, rty) {
                    self.check_binary_types(&l, &r, op);
                }
            }

            Expr::UnaryOp { expr: inner, .. } => {
                self.check_expr(inner);
            }

            Expr::Call { name, args } => {
                self.check_call(name, args);
            }

            Expr::Index { collection, index } => {
                self.check_expr(collection);
                self.check_expr(index);
            }

            Expr::ArrayLit(elems) => {
                for e in elems {
                    self.check_expr(e);
                }
            }

            Expr::SetLit(elems) => {
                for e in elems {
                    self.check_expr(e);
                }
            }

            Expr::DictLit(pairs) => {
                for (k, v) in pairs {
                    self.check_expr(k);
                    self.check_expr(v);
                }
            }

            Expr::Grouped(inner) => {
                self.check_expr(inner);
            }
        }
    }

    // ------------------------------------------------------------------
    // Call validation
    // ------------------------------------------------------------------

    fn check_call(&mut self, name: &str, args: &[Expr]) {
        // Always check all argument expressions first.
        for arg in args {
            self.check_expr(arg);
        }

        // `read` is magic — it takes exactly one string prompt argument.
        if name == "read" {
            if args.len() != 1 {
                self.error(format!(
                    "@read() requires exactly 1 argument (prompt string), got {}",
                    args.len()
                ));
            }
            return;
        }

        // Other recognised builtins: write / writeln take ≥ 1 arg.
        if name == "write" || name == "writeln" {
            if args.is_empty() {
                self.error(format!("@{}() requires at least 1 argument, got 0", name));
            }
            return;
        }

        // Remaining recognised builtins (no arg-count check needed).
        if BUILTINS.contains(&name) {
            return;
        }

        // User function
        if let Some(sig) = self.functions.get(name).cloned() {
            if args.len() != sig.params.len() {
                self.error(format!(
                    "function '{}' expects {} argument(s) but {} were supplied",
                    name,
                    sig.params.len(),
                    args.len()
                ));
            }
            // Only arguments whose type can be inferred are compared, so an
            // expression the checker can't type yet never causes a false error.
            for (i, (arg, param)) in args.iter().zip(&sig.params).enumerate() {
                if let Some(actual) = self.infer_type(arg) {
                    if !Self::types_compatible(&param.type_ann, &actual) {
                        self.error(format!(
                            "argument {} of '{}' expects {}, got {}",
                            i + 1,
                            name,
                            type_name(&param.type_ann),
                            type_name(&actual)
                        ));
                    }
                }
            }
        } else {
            self.error(format!("call to undeclared function '{}'", name));
        }
    }

    // ------------------------------------------------------------------
    // Type inference (best-effort, literals + known variables only)
    // ------------------------------------------------------------------

    fn infer_type(&self, expr: &Expr) -> Option<CyType> {
        match expr {
            Expr::IntLit(_) => Some(CyType::Int),
            Expr::LongLit(_) => Some(CyType::Long),
            Expr::FloatLit(_) => Some(CyType::Float),
            Expr::BoolLit(_) => Some(CyType::Bool),
            Expr::CharLit(_) => Some(CyType::Char),
            Expr::StringLit(_) => Some(CyType::StringType),
            Expr::NullLit => Some(CyType::Null),
            Expr::Ident(n) => self.var_type(n),
            Expr::Grouped(e) => self.infer_type(e),
            Expr::UnaryOp {
                op: UnaryOp::Neg,
                expr,
            } => self.infer_type(expr),
            _ => None, // too complex to infer without a full type-system
        }
    }

    /// Whether a value of type `actual` can be passed where `expected` is
    /// declared. `int` and `long` share a representation, and anything the
    /// checker can't fully see (`null`, unresolved names, containers without
    /// an element type) is accepted rather than risk a false error.
    fn types_compatible(expected: &CyType, actual: &CyType) -> bool {
        use CyType::*;
        match (expected, actual) {
            (Int | Long, Int | Long) => true,
            (Null | Unknown(_), _) | (_, Null | Unknown(_)) => true,
            (Arr(e), Arr(a)) | (Set(e), Set(a)) => Self::inner_compatible(e, a),
            (Dic(ek, ev), Dic(ak, av)) => {
                Self::inner_compatible(ek, ak) && Self::inner_compatible(ev, av)
            }
            _ => expected == actual,
        }
    }

    fn inner_compatible(expected: &Option<Box<CyType>>, actual: &Option<Box<CyType>>) -> bool {
        match (expected, actual) {
            (Some(e), Some(a)) => Self::types_compatible(e, a),
            _ => true,
        }
    }

    fn is_switch_constant(expr: &Expr) -> bool {
        match expr {
            Expr::IntLit(_) | Expr::LongLit(_) | Expr::CharLit(_) | Expr::BoolLit(_) => true,
            Expr::Grouped(inner) => Self::is_switch_constant(inner),
            Expr::UnaryOp {
                op: UnaryOp::Neg,
                expr,
            } => Self::is_switch_constant(expr),
            _ => false,
        }
    }

    // ------------------------------------------------------------------
    // Binary type compatibility check
    // ------------------------------------------------------------------

    fn check_binary_types(&mut self, lty: &CyType, rty: &CyType, op: &BinaryOp) {
        // String concatenation with + is valid.
        if matches!(op, BinaryOp::Add)
            && matches!(lty, CyType::StringType)
            && matches!(rty, CyType::StringType)
        {
            return;
        }

        // Comparisons between equal types are always fine.
        if matches!(op, BinaryOp::Eq | BinaryOp::NotEq | BinaryOp::StrictEq) {
            return;
        }

        // Logical ops require bool operands.
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            return; // coercion is intentionally permissive here
        }

        // Bitwise ops require integer types.
        if matches!(
            op,
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::Shl | BinaryOp::Shr
        ) {
            let l_int = matches!(lty, CyType::Int | CyType::Long);
            let r_int = matches!(rty, CyType::Int | CyType::Long);
            if !l_int || !r_int {
                self.error(format!(
                    "bitwise operator requires integer operands, got {:?} and {:?}",
                    lty, rty
                ));
            }
            return;
        }

        // Arithmetic ops: mixing string with numeric is an error.
        if matches!(lty, CyType::StringType) || matches!(rty, CyType::StringType) {
            self.error(format!(
                "cannot apply arithmetic operator to string type (got {:?} and {:?})",
                lty, rty
            ));
        }
    }
}

/// A type as it's written in Cylixin source, for error messages.
fn type_name(ty: &CyType) -> String {
    let inner = |t: &Option<Box<CyType>>| t.as_deref().map_or("?".to_string(), type_name);
    match ty {
        CyType::Int => "int".into(),
        CyType::Long => "long".into(),
        CyType::Float => "float".into(),
        CyType::StringType => "string".into(),
        CyType::Char => "char".into(),
        CyType::Bool => "bool".into(),
        CyType::Arr(t) => format!("arr<{}>", inner(t)),
        CyType::Set(t) => format!("set<{}>", inner(t)),
        CyType::Dic(k, v) => format!("dic<{}, {}>", inner(k), inner(v)),
        CyType::Null => "null".into(),
        CyType::Unknown(name) => name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::Checker;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn errors(source: &str) -> Vec<String> {
        let tokens = Lexer::new(source).tokenize().expect("lexing failed");
        let program = Parser::new(tokens).parse().expect("parsing failed");
        Checker::new()
            .check(&program)
            .into_iter()
            .map(|e| e.message)
            .collect()
    }

    const F: &str = "fun f(a: int, s: string): int then\n    return a;\nendfun\n";

    #[test]
    fn correct_argument_types_pass() {
        let source = format!(
            "{F}var n: int = 1;\nvar name: string = \"x\";\n@writeln(@f(n, name));\n@writeln(@f(-2, \"y\"));\n"
        );
        assert_eq!(errors(&source), Vec::<String>::new());
    }

    #[test]
    fn wrong_argument_type_is_reported() {
        let source = format!("{F}@writeln(@f(\"str\", \"x\"));\n");
        assert_eq!(
            errors(&source),
            ["argument 1 of 'f' expects int, got string"]
        );

        let source = format!("{F}var flag: bool = true;\n@writeln(@f(1, flag));\n");
        assert_eq!(
            errors(&source),
            ["argument 2 of 'f' expects string, got bool"]
        );
    }

    #[test]
    fn uninferable_arguments_are_not_reported() {
        // Calls, arithmetic, indexing and unannotated variables can't be typed
        // by the checker yet, so they must not produce errors.
        let source = format!(
            "{F}var xs: arr<int> = [1, 2];\nvar m = 3;\n@writeln(@f(@f(1, \"a\") + 1, \"b\"));\n@writeln(@f(xs[0], \"c\"));\n@writeln(@f(m, \"d\"));\n"
        );
        assert_eq!(errors(&source), Vec::<String>::new());
    }

    #[test]
    fn int_and_long_are_interchangeable() {
        let source = "fun g(x: long): long then\n    return x;\nendfun\n@writeln(@g(5));\n";
        assert_eq!(errors(source), Vec::<String>::new());
    }

    #[test]
    fn container_element_types_are_compared() {
        let source = "fun total(xs: arr<int>): int then\n    return 0;\nendfun\nvar names: arr<string> = [\"a\"];\nvar nums: arr<int> = [1];\n@writeln(@total(nums));\n@writeln(@total(names));\n";
        assert_eq!(
            errors(source),
            ["argument 1 of 'total' expects arr<int>, got arr<string>"]
        );
    }
}
