// Presswork changed this file. Refer to third-party/typst/README.md.
use comemo::Tracked;
use ecow::eco_format;
use typst_library::World;
use typst_library::diag::{HintedString, SourceResult, bail, warning};
use typst_library::engine::Engine;
use typst_library::foundations::{Binding, Context, IntoValue, Scopes, Value};
use typst_syntax::Span;
use typst_syntax::ast::{self, AstNode};

use crate::FlowEvent;

/// The maximum number of set and show rules that apply at the same place.
const MAX_RULES: usize = 5_000;

/// A virtual machine.
///
/// Holds the state needed to [evaluate](crate::eval()) Typst sources. A
/// new virtual machine is created for each module evaluation and function call.
pub struct Vm<'a> {
    /// The underlying virtual typesetter.
    pub engine: Engine<'a>,
    /// A control flow event that is currently happening.
    pub flow: Option<FlowEvent>,
    /// The stack of scopes.
    pub scopes: Scopes<'a>,
    /// A span that is currently under inspection. If this is `Some`, we're in
    /// tracing mode, and will record every value the given span sees.
    pub inspected: Option<Span>,
    /// Data that is contextually made accessible to code behind the scenes.
    pub context: Tracked<'a, Context<'a>>,
    /// The number of set and show rules that apply to the current expression.
    rules: usize,
}

impl<'a> Vm<'a> {
    /// Create a new virtual machine.
    pub fn new(
        engine: Engine<'a>,
        context: Tracked<'a, Context<'a>>,
        scopes: Scopes<'a>,
        target: Span,
    ) -> Self {
        let inspected = target.id().and_then(|id| engine.traced.get(id));
        Self { engine, context, flow: None, scopes, inspected, rules: 0 }
    }

    /// Evaluates the content after a set or show rule.
    ///
    /// Each rule nests this content one level deeper, and all later steps go
    /// through the levels with recursion. Without a limit, a file with very many
    /// rules needs more than the available stack, which ends the process.
    pub(crate) fn after_rule<T>(
        &mut self,
        span: Span,
        f: impl FnOnce(&mut Self) -> SourceResult<T>,
    ) -> SourceResult<T> {
        if self.rules >= MAX_RULES {
            bail!(
                span, "maximum number of set and show rules exceeded";
                hint: "each rule applies to all content after it in the same block";
                hint: "to end a rule earlier, put it in a block with its content";
            );
        }
        self.rules += 1;

        // Stacker is broken on WASM.
        #[cfg(target_arch = "wasm32")]
        let result = f(self);

        #[cfg(not(target_arch = "wasm32"))]
        let result = stacker::maybe_grow(64 * 1024, 2 * 1024 * 1024, || f(self));

        self.rules -= 1;
        result
    }

    /// Access the underlying world.
    pub fn world(&self) -> Tracked<'a, dyn World + 'a> {
        self.engine.world
    }

    /// Bind a value to an identifier.
    ///
    /// This will create a [`Binding`] with the value and the identifier's span.
    pub fn define(&mut self, var: ast::Ident, value: impl IntoValue) {
        self.bind(var, Binding::new(value, var.span()));
    }

    /// Insert a binding into the current scope.
    ///
    /// This will insert the value into the top-most scope and make it available
    /// for dynamic tracing, assisting IDE functionality.
    pub fn bind(&mut self, var: ast::Ident, binding: Binding) {
        self.trace_at(var.span(), binding.read());

        // This will become an error in the parser if `is` becomes a keyword.
        if var.get() == "is" {
            self.engine.sink.warn(warning!(
                var.span(),
                "`is` will likely become a keyword in future versions and will \
                not be allowed as an identifier";
                hint: "rename this variable to avoid future errors";
                hint: "try `is_` instead";
            ));
        }

        self.scopes.top.bind(var.get().clone(), binding);
    }

    /// Helper to only call [`Self::trace`] for a value if we're inspecting its
    /// span. This method (or `trace`) should be called for every value produced
    /// by an expression.
    pub fn trace_at(&mut self, span: Span, value: &Value) {
        if self.inspected == Some(span) {
            self.trace(value.clone());
        }
    }

    /// Trace a value. Tracing powers IDE tooltips and hover info. This method
    /// should be called for every value produced by an expression.
    #[cold]
    pub fn trace(&mut self, value: Value) {
        self.engine
            .sink
            .value(value, self.context.styles().ok().map(|s| s.to_map()));
    }
}

/// Provide a hint if the callee is a shadowed standard library function.
pub fn hint_if_shadowed_std(
    vm: &mut Vm,
    callee: &ast::Expr,
    mut err: HintedString,
) -> HintedString {
    if let ast::Expr::Ident(ident) = callee {
        let ident = ident.get();
        if vm.scopes.check_std_shadowed(ident) {
            err.hint(eco_format!(
                "use `std.{ident}` to access the shadowed standard library function",
            ));
        }
    }
    err
}
