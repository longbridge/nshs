//! The optimization passes, in order.

use nshs_diagnostics::map::HashSet;
use nshs_mir::{FuncId, Program};

use crate::timings::Timings;

/// Optimizes `mir`. Functions may move: `roots`, those the host calls, are
/// updated. `made`: the constants to make even if nothing reads them, by
/// their keys.
pub(crate) fn optimize(
    mir: &mut Program,
    roots: &mut [FuncId],
    made: &HashSet<u64>,
    t: &mut Timings,
) {
    let drop_unreachable = |mir: &mut Program, roots: &mut [FuncId]| {
        let dropped = nshs_mir::drop_unreachable_functions(mir, roots, made);
        if nshs_diagnostics::timing::enabled() {
            let left = mir.funcs.len();
            eprintln!("timing {dropped} unreachable functions dropped, {left} left");
        }
    };
    drop_unreachable(mir, roots);
    t.lap("drop_unreachable_functions");
    t.functions(mir, "lowered");
    nshs_mir::insert_null_checks(mir);
    t.lap("insert_null_checks");
    // (Before the others: they lose which fields code assigns.)
    nshs_mir::resolve_flows(mir, roots);
    t.lap("resolve_flows");
    nshs_mir::devirtualize_interfaces(mir);
    t.lap("devirtualize_interfaces");
    nshs_mir::eliminate_bounds_checks_dataflow(mir);
    t.lap("eliminate_bounds_checks_dataflow");
    nshs_mir::fold_constant_globals(mir);
    t.lap("fold_constant_globals");
    nshs_mir::simplify_branches(mir);
    t.lap("simplify_branches");
    nshs_mir::inline_small_functions(mir);
    t.lap("inline_small_functions");
    if nshs_mir::devirtualize_interfaces(mir) {
        nshs_mir::inline_small_functions(mir);
    }
    t.lap("devirtualize_interfaces 2");
    nshs_mir::scalar_replace_aggregates(mir);
    t.lap("scalar_replace_aggregates");
    nshs_mir::localize_dynamic_values(mir);
    t.lap("localize_dynamic_values");
    nshs_mir::fold_constants(mir);
    nshs_mir::simplify_branches(mir);
    t.lap("fold_constants");
    nshs_mir::hoist_loop_invariants(mir);
    t.lap("hoist_loop_invariants");
    // `i++` lowers to `t = i; u = t + 1; i = u`: copy propagation leaves
    // `i = i + 1`, the form the narrowing passes recognize.
    nshs_mir::propagate_copies(mir);
    t.lap("propagate_copies");
    use nshs_diagnostics::timing::part;
    let narrowed = part("narrow_int_loops", || nshs_mir::narrow_int_loops(mir));
    let (versioned, fallbacks) = part("version_int_loops", || nshs_mir::version_int_loops(mir));
    let int_versions = part("version_int_params", || {
        nshs_mir::version_int_params(mir, &fallbacks)
    });
    let changed = part("integer_arithmetic", || {
        nshs_mir::integer_arithmetic(mir, &int_versions)
    });
    if changed || versioned || narrowed || !int_versions.is_empty() {
        part("fold_constants", || nshs_mir::fold_constants(mir));
    }
    t.lap("integer passes");
    nshs_mir::eliminate_bounds_checks(mir);
    t.lap("eliminate_bounds_checks");
    nshs_mir::reuse_reads(mir);
    t.lap("reuse_reads");
    nshs_mir::propagate_copies(mir);
    t.lap("propagate_copies 2");
    nshs_mir::insert_null_checks(mir);
    t.lap("insert_null_checks 2");
    nshs_mir::merge_blocks(mir);
    t.lap("merge_blocks");
    // (Last: for the interpreter, and out of the form the others look for.)
    nshs_mir::gather_first_values(mir);
    t.lap("gather_first_values");
    nshs_mir::copy_objects(mir);
    t.lap("copy_objects");
    nshs_mir::arrange_blocks(mir);
    t.lap("arrange_blocks");
    // (Those inlined everywhere.)
    drop_unreachable(mir, roots);
    t.lap("drop_unreachable_functions 2");
    t.functions(mir, "optimized");
    nshs_mir::census::report(mir);
}
