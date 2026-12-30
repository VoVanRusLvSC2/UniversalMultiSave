//! Constrained host for the vendored Recovery language tools. Only SDK
//! bundles and developer probes are evaluated. Galaxy is always data.
pub mod analysis;
pub mod bundle;
pub mod catalog;
pub mod frontend;
mod parse;
mod projection;
pub use projection::{
    dialogs::DialogProjection, dynamic_plan, library as library_projection, mirrors,
};
pub mod query;
use rquickjs::{function::Args, CatchResultExt, CaughtError, Context, Function, Runtime, Value};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    Null,
    Boolean(bool),
    Integer(i32),
    Number(f64),
    Text(String),
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// A well-formed query that cannot support the requested rewrite.
    /// The caller can preserve the original handler without losing the map.
    InvalidPlan(String),
    Stack(String),
    Query(String),
}

impl Failure {
    fn caught(error: CaughtError<'_>) -> Self {
        if matches!(&error, CaughtError::Value(value) if value.is_null()) {
            return Self::Query("null".into());
        }
        let message = error.to_string();
        // QuickJS and QuickJS-NG use different messages. Inspect the
        // exception headline only, never a function name in its backtrace.
        let headline = message.lines().next().unwrap_or("").to_ascii_lowercase();
        if headline.contains("stack overflow")
            || headline.contains("maximum call stack size exceeded")
        {
            Self::Stack(message)
        } else {
            Self::Query(message)
        }
    }
}

fn scalar(value: Value<'_>) -> rquickjs::Result<Scalar> {
    Ok(if value.is_null() || value.is_undefined() {
        Scalar::Null
    } else if let Some(b) = value.as_bool() {
        Scalar::Boolean(b)
    } else if let Some(i) = value.as_int() {
        Scalar::Integer(i)
    } else if let Some(f) = value.as_number() {
        Scalar::Number(f)
    } else if let Some(s) = value.as_string() {
        Scalar::Text(s.to_string()?)
    } else {
        return Err(rquickjs::Error::new_from_js("object", "Recovery scalar"));
    })
}

const MIB: usize = 1024 * 1024;
/// Large semantic queries must be able to finish under parallel CPU load.
/// Every query gets a new bounded deadline, including after a long query.
pub fn seconds(full: bool, name: &str, characters: usize) -> u64 {
    let base = if full { 90 } else { 35 };
    if matches!(name, "umsTree" | "umsProject") {
        base.max((characters.div_ceil(MIB).min(6) as u64 * 35).min(180))
    } else {
        base
    }
}

pub struct Engine {
    context: Context,
    runtime: Runtime,
    full: bool,
    serial: u64,
}

impl Engine {
    pub fn new(bundle: &str, full: bool, memory: usize, stack: usize) -> Result<Self, Failure> {
        let runtime = Runtime::new().map_err(|e| Failure::Query(e.to_string()))?;
        runtime.set_memory_limit(memory);
        runtime.set_max_stack_size(stack);
        let context = Context::full(&runtime).map_err(|e| Failure::Query(e.to_string()))?;
        let vm = Self {
            context,
            runtime,
            full,
            serial: 0,
        };
        vm.deadline(seconds(full, "", 0));
        vm.context.with(|ctx| {
            ctx.eval::<(), _>(bundle)
                .catch(&ctx)
                .map_err(Failure::caught)
        })?;
        Ok(vm)
    }

    fn deadline(&self, seconds: u64) {
        let start = Instant::now();
        let limit = Duration::from_secs(seconds);
        self.runtime
            .set_interrupt_handler(Some(Box::new(move || start.elapsed() >= limit)));
    }

    pub fn set_memory(&mut self, limit: usize) {
        self.runtime.set_memory_limit(limit);
    }

    /// Keep a function returned by an SDK probe in its original realm.
    /// No QuickJS handle crosses the thread or language boundary.
    pub fn probe(&mut self, script: &str) -> Result<(Option<String>, Scalar), Failure> {
        self.deadline(seconds(self.full, "", 0));
        self.serial += 1;
        let key = format!("__ums_probe_{}", self.serial);
        self.context.with(|ctx| {
            let value = ctx
                .eval::<Value, _>(script)
                .catch(&ctx)
                .map_err(Failure::caught)?;
            if value.is_function() {
                ctx.globals()
                    .set(key.as_str(), value)
                    .catch(&ctx)
                    .map_err(Failure::caught)?;
                Ok((Some(key), Scalar::Null))
            } else {
                Ok((None, scalar(value).catch(&ctx).map_err(Failure::caught)?))
            }
        })
    }

    pub fn call(&mut self, name: &str, values: &[Scalar]) -> Result<Scalar, Failure> {
        let size = match (name, values.first()) {
            ("umsTree" | "umsProject", Some(Scalar::Text(s))) => s.chars().count(),
            _ => 0,
        };
        self.deadline(seconds(self.full, name, size));
        self.context.with(|ctx| {
            let run = || -> rquickjs::Result<Scalar> {
                let function: Function = ctx.globals().get(name)?;
                let mut args = Args::new(ctx.clone(), values.len());
                for arg in values {
                    match arg {
                        Scalar::Null => args.push_arg(Value::new_null(ctx.clone()))?,
                        Scalar::Boolean(v) => args.push_arg(*v)?,
                        Scalar::Integer(v) => args.push_arg(*v)?,
                        Scalar::Number(v) => args.push_arg(*v)?,
                        Scalar::Text(s) => args.push_arg(s.as_str())?,
                    }
                }
                scalar(function.call_arg(args)?)
            };
            run().catch(&ctx).map_err(Failure::caught)
        })
    }
}

/// Retry a pure query in a new realm with an explicitly reserved native
/// stack. This does not change the default stack size for unrelated threads.
pub fn deep_query(
    bundle: &str,
    full: bool,
    memory: usize,
    name: &str,
    args: &[Scalar],
) -> Result<Scalar, Failure> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("ums-deep-ast".into())
            // Keep native stack headroom beyond the JS cutoff, including
            // the larger per-call cost of debug MSVC builds.
            .stack_size(32 * MIB)
            .spawn_scoped(scope, || {
                Engine::new(bundle, full, memory, 16 * MIB)?.call(name, args)
            })
            .map_err(|e| Failure::Query(e.to_string()))?
            .join()
            .map_err(|_| Failure::Query("Recovery worker failed".into()))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_inputs_and_null_diagnostics() {
        let mut vm = Engine::new(
            "function f(...x){return JSON.stringify(x)} function nothing(){return null}",
            false,
            32 * MIB,
            MIB,
        )
        .unwrap();
        let args = [
            Scalar::Boolean(false),
            Scalar::Text("😀\0\"".into()),
            Scalar::Null,
            Scalar::Integer(0),
            Scalar::Number(0.5),
        ];
        assert_eq!(
            vm.call("f", &args),
            Ok(Scalar::Text("[false,\"😀\\u0000\\\"\",null,0,0.5]".into()))
        );
        assert_eq!(vm.call("nothing", &[]), Ok(Scalar::Null));
        assert!(vm.call("missing", &[]).is_err());
    }
    #[test]
    fn deep_syntax_retries_in_a_fresh_realm() {
        let bundle = "function depth(n){return n ? 1 + depth(n - 1) : 0;}";
        let mut vm = Engine::new(bundle, false, 32 * MIB, 64 * 1024).unwrap();
        let args = [Scalar::Integer(500)];
        let failure = vm.call("depth", &args).unwrap_err();
        assert!(matches!(failure, Failure::Stack(_)), "{failure:?}");
        assert_eq!(
            deep_query(bundle, false, 32 * MIB, "depth", &args),
            Ok(Scalar::Integer(500))
        );
    }

    #[test]
    fn probes_do_not_mutate_retry_context() {
        let bundle = "function f(){ return 2; }";
        let mut vm = Engine::new(bundle, false, 32 * MIB, MIB).unwrap();
        let (key, _) = vm.probe("f = () => 3").unwrap();
        assert_eq!(vm.call(&key.unwrap(), &[]), Ok(Scalar::Integer(3)));
        assert_eq!(
            deep_query(bundle, false, 32 * MIB, "f", &[]),
            Ok(Scalar::Integer(2))
        );
    }
    #[test]
    fn handles_deadline_and_exception_separately() {
        let vm = Engine::new("", false, 32 * MIB, MIB).unwrap();
        vm.deadline(0);
        let err = vm.context.with(|ctx| {
            ctx.eval::<(), _>("while(true){}")
                .catch(&ctx)
                .unwrap_err()
                .to_string()
        });
        assert!(err.contains("interrupted"), "{err}");
        assert_eq!(seconds(false, "umsTree", 1), 35);
        assert_eq!(seconds(false, "umsTree", 3 * MIB), 105);
        assert_eq!(seconds(true, "umsProject", 2), 90);
        assert_eq!(seconds(false, "umsTree", 8 * MIB), 180);
        assert_eq!(seconds(false, "umsBindingOrder", 8 * MIB), 35);
    }
}
