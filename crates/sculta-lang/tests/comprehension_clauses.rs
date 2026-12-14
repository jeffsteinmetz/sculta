//! Language fixes: comprehensions with several `for` clauses and `if` filters, comparisons and
//! `and` / `or` / `not`, statements that carry on over a line break at an operator, nested mesh
//! lists, and `limits(...)` for the macro-call and loop budgets.
use sculta_core::Scene;
use sculta_lang::{eval_script, Dialect};

fn run(src: &str) -> Result<Scene, String> {
    let mut s = Scene::new();
    eval_script(&mut s, Dialect::Pipe, src)?;
    Ok(s)
}

/// The scalar `v` after running `src`.
fn v(src: &str) -> f64 {
    let s = run(src).unwrap_or_else(|e| panic!("{src}\n-> {e}"));
    s.get_scalar("v").unwrap_or_else(|| panic!("{src}\n-> no scalar v"))
}

fn err(src: &str) -> String {
    match run(src) {
        Ok(_) => panic!("expected an error from:\n{src}"),
        Err(e) => e,
    }
}

// ---------- several `for` clauses, and `if` filters ----------

#[test]
fn two_for_clauses_are_nested_loops_left_to_right() {
    assert_eq!(v("v = len([1 for i in range(3) for j in range(4)])"), 12.0);
    // every (i, j) once: 4 * 10 * (0 + 1 + 2) + 3 * (0 + 1 + 2 + 3)
    assert_eq!(v("v = sum([10 * i + j for i in range(3) for j in range(4)])"), 138.0);
}

#[test]
fn a_later_clause_may_use_an_earlier_loop_variable() {
    // 0 + 1 + 2 + 3 items
    assert_eq!(v("v = len([(i, j) for i in range(4) for j in range(i)])"), 6.0);
    assert_eq!(v("v = sum([j for i in range(4) for j in range(i)])"), 4.0); // 0 + (0+1) + (0+1+2)
}

#[test]
fn three_clauses_and_tuple_targets() {
    assert_eq!(v("v = len([1 for (a, b) in [(1, 2), (3, 4)] for c in range(3) for d in range(2)])"), 12.0);
}

#[test]
fn if_filters_keep_only_items_whose_condition_holds() {
    assert_eq!(v("v = len([i for i in range(10) if i % 2 == 0])"), 5.0);
    assert_eq!(v("v = sum([i for i in range(10) if i > 2 if i < 6])"), 12.0); // 3 + 4 + 5
    assert_eq!(v("v = len([1 for i in range(5) if i >= 2 for j in range(i) if j != 1])"), 6.0); // i=2:1, 3:2, 4:3
}

#[test]
fn a_filter_reads_the_seeded_random_number() {
    let kept = v("v = len([i for i in range(200) if rand(i, 3) < 0.25])");
    assert!(kept > 25.0 && kept < 75.0, "kept {kept} of 200 at p = 0.25");
}

#[test]
fn loop_variables_are_put_back_after_the_comprehension() {
    assert_eq!(v("i = 7\nj = 9\nxs = [1 for i in range(3) for j in range(2)]\nv = i * 10 + j"), 79.0);
    let e = err("xs = [1 for i in range(3) for j in range(2)]\nv = j");
    assert!(e.contains("unknown identifier 'j'"), "{e}");
}

#[test]
fn clause_errors_say_what_went_wrong() {
    assert!(err("v = len([i for i in range(3) if])").contains("missing condition after 'if'"));
    assert!(err("v = len([i for i range(3)])").contains("expected 'in'"));
    assert!(err("v = len([i for i in range(3) for j in \"ab\"])").contains("list comprehension"));
}

#[test]
fn comprehensions_with_clauses_make_meshes() {
    let s = run("grid = [box(0.2, 0.2, 0.2, at=(i, j, 0)) for i in range(3) for j in range(3) if i != j] | mat(\"m\")")
        .unwrap();
    let names = s.part_names();
    assert!(names.contains(&"grid".to_string()), "{names:?}");
}

// ---------- comparisons, and / or / not ----------

#[test]
fn comparisons_give_booleans_that_count_as_one_and_zero_in_filters() {
    for (expr, want) in [
        ("1 < 2", true),
        ("2 < 2", false),
        ("2 <= 2", true),
        ("3 > 2", true),
        ("2 >= 3", false),
        ("2 == 2", true),
        ("2 != 2", false),
        ("0 < 0.5 <= 1", true),
        ("0 < 1.5 <= 1", false),
        ("\"a\" == \"a\"", true),
        ("\"a\" != \"b\"", true),
        ("1 + 1 == 2", true),
        ("2 * 3 > 5 and 1 < 2", true),
    ] {
        let got = v(&format!("v = len([1 for k in range(1) if {expr}])"));
        assert_eq!(got, if want { 1.0 } else { 0.0 }, "{expr}");
    }
}

#[test]
fn and_or_not_combine_conditions() {
    for (expr, want) in [
        ("1 < 2 and 2 < 3", true),
        ("1 < 2 and 3 < 2", false),
        ("1 > 2 or 2 < 3", true),
        ("not 1 > 2", true),
        ("not (1 < 2 and 2 < 3)", false),
        ("1 > 2 or not 2 > 3 and 1 == 1", true), // not > and > or
    ] {
        let got = v(&format!("v = len([1 for k in range(1) if {expr}])"));
        assert_eq!(got, if want { 1.0 } else { 0.0 }, "{expr}");
    }
}

#[test]
fn a_comparison_counts_as_one_or_zero_in_arithmetic() {
    assert_eq!(v("v = 10 * (2 > 1) + (1 > 2)"), 10.0);
    assert_eq!(v("v = sum([2 * (i % 3 == 0) for i in range(7)])"), 6.0); // i = 0, 3, 6
}

#[test]
fn comparing_unlike_values_is_an_error() {
    assert!(err("v = len([1 for k in range(1) if 1 < \"a\"])").contains("compares two numbers"));
}

// ---------- statements over several lines ----------

#[test]
fn a_line_ending_in_an_operator_carries_on() {
    assert_eq!(v("v = 1 +\n  2 *\n  3"), 7.0);
    assert_eq!(v("def f(a, b) = a +\n    b\nv = f(2, 3)"), 5.0);
    assert_eq!(v("v =\n  4"), 4.0);
}

#[test]
fn a_line_starting_with_an_operator_carries_on() {
    assert_eq!(v("v = 1\n  + 2\n  + 3"), 6.0);
    assert_eq!(v("v = 2\n  * 5"), 10.0);
    assert_eq!(v("v = len([1 for k in range(1) if 1 < 2\n  and 2 < 3])"), 1.0);
    assert_eq!(v("t = 1 < 2\n  and 3 < 2\nv = len([1 for k in range(1) if t])"), 0.0);
}

#[test]
fn a_line_starting_with_minus_is_a_new_statement() {
    // `-` may be a sign, so it never joins the line above: `- 2` here is a statement of its own
    // (an expression statement), and v stays 1.
    assert_eq!(v("v = 1\nw = 3\n- 2"), 1.0);
}

#[test]
fn a_line_starting_with_floor_division_is_still_the_comment_error() {
    assert!(err("v = 1\n// a comment").contains("comment"));
}

// ---------- lists of lists of meshes ----------

#[test]
fn nested_lists_of_meshes_are_flattened() {
    let s = run(
        "def pair(x) = [box(0.1, 0.1, 0.1, at=(x, 0, 0)), box(0.1, 0.1, 0.1, at=(x, 1, 0))]\n\
         p = [pair(i) for i in range(3)] | mat(\"m\")",
    )
    .unwrap();
    let m = s.get_part("p").unwrap();
    assert!(m.verts.len() >= 6 * 8, "six boxes, got {} vertices", m.verts.len());
    // union() takes them too
    run("def pair(x) = [box(0.1, 0.1, 0.1, at=(x, 0, 0)), box(0.1, 0.1, 0.1, at=(x, 1, 0))]\nq = union([pair(i) for i in range(2)])").unwrap();
}

// ---------- limits(...) ----------

#[test]
fn the_macro_budget_error_names_limits() {
    let e = err("def f(i) = i\nxs = [f(i) for i in range(500) for j in range(5)]");
    assert!(e.contains("limits(macro_calls=N)"), "{e}");
}

#[test]
fn limits_raises_the_budgets_up_to_the_ceiling() {
    assert_eq!(v("limits(macro_calls=4000)\ndef f(i) = i\nv = len([f(i) for i in range(500) for j in range(5)])"), 2500.0);
    assert_eq!(v("limits(comp_steps=20000)\nv = len([1 for i in range(200) for j in range(60)])"), 12000.0);
    assert!(err("limits(macro_calls=100000)").contains("ceiling"));
    assert!(err("limits()").contains("macro_calls=N"));
}

#[test]
fn limits_never_lowers_a_budget() {
    // asking for less than the default keeps the default
    assert_eq!(v("limits(macro_calls=1)\ndef f(i) = i\nv = len([f(i) for i in range(100)])"), 100.0);
}
