//! Phase 8: Query depth and complexity limits for GraphQL.
//!
//! Parses the query into a real GraphQL AST (rather than brace-counting) so complexity
//! reflects actual field selections. This matters because a brace-counting complexity score
//! only grows with nesting, not with the number of fields selected at a given level: a query
//! that aliases the same expensive field thousands of times in one selection set has the same
//! brace-count as a query with a single field, so it sails through depth/complexity checks that
//! don't count individual field selections. Field-based counting scores each selected field
//! (including aliases and fields reached via fragment spreads) by its nesting depth, so wide
//! shallow queries are penalized proportionally to their width.
//!
//! Complexity is enforced by default now (not opt-in): GRAPHQL_MAX_QUERY_COMPLEXITY only
//! overrides the default, it no longer gates whether the check runs at all.

use graphql_parser::query::{
    Definition, Field, FragmentDefinition, OperationDefinition, Selection, SelectionSet,
    TypeCondition, Value,
};
use std::collections::{HashMap, HashSet};

/// Default maximum allowed query depth (configurable via env).
pub const DEFAULT_MAX_QUERY_DEPTH: u32 = 10;

/// Default maximum complexity score (configurable via env).
/// Depth-weighted: each selected field (including aliases) at depth d adds d to the total.
pub const DEFAULT_MAX_QUERY_COMPLEXITY: u64 = 250;

/// Most calls to core that one request may cause. The shop's largest query, a full product list,
/// needs about 150, and the largest admin one about 550.
pub const MAX_BACKEND_CALLS: u64 = 300;
pub const MAX_ADMIN_BACKEND_CALLS: u64 = 1000;

/// Deepest nesting of brackets, or of fragments inside fragments, that is analysed at all.
/// Both this file and the GraphQL parsers recurse once per level, so unbounded nesting would
/// overflow the stack and abort the process. Far above what the depth limit lets through.
const MAX_NESTING: usize = 64;

/// Most variables one request may declare. The shop never needs more than a few.
const MAX_VARIABLES: usize = 50;

/// Maximum allowed page size for list fields (limit/offset pagination).
pub const MAX_PAGE_SIZE: i64 = 50;

#[derive(Debug, Clone, Copy, Default)]
pub struct QueryMetrics {
    pub depth: u32,
    pub complexity: u64,
    /// Calls to core this can cause when every list is full.
    pub backend_calls: u64,
    pub has_mutation: bool,
}

fn collect_fragments<'a, 'd>(
    doc: &'d graphql_parser::query::Document<'a, &'a str>,
) -> HashMap<&'a str, &'d FragmentDefinition<'a, &'a str>> {
    let mut map = HashMap::new();
    for def in &doc.definitions {
        if let Definition::Fragment(frag) = def {
            map.insert(frag.name, frag);
        }
    }
    map
}

fn nested_too_deeply() -> String {
    format!("nested more than {MAX_NESTING} levels deep")
}

/// Rejects over-nested text before the recursive parser sees it, in one pass and without
/// recursion. Strings and comments are skipped by the parser's own rules, so nothing it would
/// read as a bracket can be hidden from this check.
fn check_bracket_nesting(query: &str) -> Result<(), String> {
    let bytes = query.as_bytes();
    let mut nesting = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' | b'(' => {
                nesting += 1;
                if nesting > MAX_NESTING {
                    return Err(nested_too_deeply());
                }
            }
            b'}' | b']' | b')' => nesting = nesting.saturating_sub(1),
            b'#' => {
                while i < bytes.len() && !matches!(bytes[i], b'\n' | b'\r') {
                    i += 1;
                }
            }
            b'"' if bytes[i..].starts_with(b"\"\"\"") => {
                i += 3;
                let start = i;
                while i < bytes.len()
                    && !(bytes[i..].starts_with(b"\"\"\"") && (i == start || bytes[i - 1] != b'\\'))
                {
                    i += 1;
                }
                i += 2;
            }
            b'"' => {
                i += 1;
                // A line break ends the scan of an unterminated string; the parser rejects it.
                while i < bytes.len() && !matches!(bytes[i], b'"' | b'\n') {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

/// Cost of a selection set, counted as if it sat at the top level (depth 1).
#[derive(Clone, Copy, Default)]
struct Cost {
    fields: u64,
    /// Sum of the depths of all selected fields.
    complexity: u64,
    depth: u32,
    backend_calls: u64,
}

struct CostWalker<'a, 'd> {
    variables: &'d serde_json::Value,
    fragments: HashMap<&'a str, &'d FragmentDefinition<'a, &'a str>>,
    /// Each fragment is walked once and its cost reused, however often it is spread.
    known: HashMap<&'a str, Cost>,
    visiting: HashSet<&'a str>,
}

/// The page size a caller gives a list, directly or as `limit` inside an input object.
fn requested_limit<'a>(
    arguments: &[(&'a str, Value<'a, &'a str>)],
    variables: &serde_json::Value,
) -> Option<i64> {
    fn number<'a>(value: &Value<'a, &'a str>, variables: &serde_json::Value) -> Option<i64> {
        match value {
            Value::Int(n) => n.as_i64(),
            Value::String(text) => text.parse().ok(),
            Value::Variable(name) => json_number(variables.get(*name)?),
            _ => None,
        }
    }
    fn json_number(value: &serde_json::Value) -> Option<i64> {
        value
            .as_i64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
    }
    arguments.iter().find_map(|(name, value)| match value {
        _ if *name == "limit" => number(value, variables),
        Value::Object(input) => number(input.get("limit")?, variables),
        Value::Variable(input) => json_number(variables.get(*input)?.get("limit")?),
        _ => None,
    })
}

/// How many records a field can return. Fields inside a record look up that record's own rows:
/// one each, except the lines of an order.
fn list_size<'a>(
    field: &Field<'a, &'a str>,
    top_level: bool,
    variables: &serde_json::Value,
) -> u64 {
    let size = match requested_limit(&field.arguments, variables) {
        Some(limit) => limit.clamp(1, MAX_PAGE_SIZE),
        None if top_level => MAX_PAGE_SIZE,
        None if field.name == "orderDetails" => 10,
        None => 1,
    };
    size as u64
}

impl<'a> CostWalker<'a, '_> {
    fn add_selection_set(
        &mut self,
        selection_set: &SelectionSet<'a, &'a str>,
        depth: u32,
        top_level: bool,
        cost: &mut Cost,
    ) -> Result<(), String> {
        cost.depth = cost.depth.max(depth);
        for item in &selection_set.items {
            match item {
                Selection::Field(field) => {
                    // Each selected field (including aliases) is charged for its own depth, so
                    // N aliases of the same field at depth d cost N*d, not a flat amount.
                    cost.fields = cost.fields.saturating_add(1);
                    cost.complexity = cost.complexity.saturating_add(u64::from(depth));
                    let has_fields = !field.selection_set.items.is_empty();
                    let mut calls = 0u64;
                    if top_level || has_fields || field.name == "stockQuantity" {
                        calls = 1;
                    }
                    if has_fields {
                        let before = std::mem::take(&mut cost.backend_calls);
                        self.add_selection_set(&field.selection_set, depth + 1, false, cost)?;
                        let records = list_size(field, top_level, self.variables);
                        calls = calls.saturating_add(cost.backend_calls.saturating_mul(records));
                        cost.backend_calls = before;
                    }
                    cost.backend_calls = cost.backend_calls.saturating_add(calls);
                }
                Selection::InlineFragment(inline) => {
                    // Inline fragments don't add a selection nesting level of their own.
                    self.add_selection_set(&inline.selection_set, depth, top_level, cost)?;
                }
                Selection::FragmentSpread(spread) => {
                    let fragment = self.fragment_cost(spread.fragment_name)?;
                    let above = depth - 1;
                    cost.fields = cost.fields.saturating_add(fragment.fields);
                    cost.complexity = cost
                        .complexity
                        .saturating_add(fragment.complexity)
                        .saturating_add(fragment.fields.saturating_mul(u64::from(above)));
                    cost.depth = cost.depth.max(above.saturating_add(fragment.depth));
                    cost.backend_calls = cost.backend_calls.saturating_add(fragment.backend_calls);
                }
            }
        }
        Ok(())
    }

    fn fragment_cost(&mut self, name: &'a str) -> Result<Cost, String> {
        if let Some(cost) = self.known.get(name) {
            return Ok(*cost);
        }
        let Some(fragment) = self.fragments.get(name).copied() else {
            return Ok(Cost::default());
        };
        // Guard against fragment cycles (invalid GraphQL, but don't loop forever on it).
        if !self.visiting.insert(name) {
            return Ok(Cost::default());
        }
        if self.visiting.len() > MAX_NESTING {
            return Err(nested_too_deeply());
        }
        let mut cost = Cost::default();
        let TypeCondition::On(on) = fragment.type_condition;
        let top_level = matches!(on, "QueryRoot" | "MutationRoot");
        self.add_selection_set(&fragment.selection_set, 1, top_level, &mut cost)?;
        self.visiting.remove(name);
        self.known.insert(name, cost);
        Ok(cost)
    }
}

fn operation_selection_set<'a, 'b>(
    def: &'b Definition<'a, &'a str>,
) -> Option<&'b SelectionSet<'a, &'a str>> {
    match def {
        Definition::Operation(op) => Some(match op {
            OperationDefinition::SelectionSet(s) => s,
            OperationDefinition::Query(q) => &q.selection_set,
            OperationDefinition::Mutation(m) => &m.selection_set,
            OperationDefinition::Subscription(s) => &s.selection_set,
        }),
        Definition::Fragment(_) => None,
    }
}

/// Parses `query` and computes its real depth/complexity by walking the AST (fields, aliases,
/// inline fragments, and fragment spreads all counted), instead of brace-counting.
pub fn analyze_query(query: &str) -> Result<QueryMetrics, String> {
    analyze_request(query, &serde_json::Value::Null)
}

/// Like [`analyze_query`], and reads the page sizes that are given as variables.
pub fn analyze_request(query: &str, variables: &serde_json::Value) -> Result<QueryMetrics, String> {
    check_bracket_nesting(query)?;
    let doc = graphql_parser::parse_query::<&str>(query).map_err(|e| e.to_string())?;
    let variable_count: usize = doc
        .definitions
        .iter()
        .map(|def| match def {
            Definition::Operation(OperationDefinition::Query(q)) => q.variable_definitions.len(),
            Definition::Operation(OperationDefinition::Mutation(m)) => m.variable_definitions.len(),
            Definition::Operation(OperationDefinition::Subscription(s)) => {
                s.variable_definitions.len()
            }
            _ => 0,
        })
        .sum();
    if variable_count > MAX_VARIABLES {
        return Err(format!("too many variables (at most {MAX_VARIABLES})"));
    }
    let has_mutation = doc
        .definitions
        .iter()
        .any(|def| matches!(def, Definition::Operation(OperationDefinition::Mutation(_))));
    let mut walker = CostWalker {
        variables,
        fragments: collect_fragments(&doc),
        known: HashMap::new(),
        visiting: HashSet::new(),
    };
    let mut total = Cost::default();
    for def in &doc.definitions {
        if let Some(selection_set) = operation_selection_set(def) {
            walker.add_selection_set(selection_set, 1, true, &mut total)?;
        }
    }
    // A fragment that nothing uses is still checked, and each mistake in it is reported.
    let unused: Vec<&str> = walker
        .fragments
        .keys()
        .filter(|name| !walker.known.contains_key(*name))
        .copied()
        .collect();
    for name in unused {
        let fragment = walker.fragment_cost(name)?;
        total.complexity = total.complexity.saturating_add(fragment.complexity);
        total.depth = total.depth.max(fragment.depth);
    }
    Ok(QueryMetrics {
        depth: total.depth,
        complexity: total.complexity,
        backend_calls: total.backend_calls,
        has_mutation,
    })
}

/// Back-compat convenience wrapper around [`analyze_query`] for callers that just want a number
/// and don't need to distinguish "invalid query" from "zero complexity/depth".
pub fn compute_query_depth(query: &str) -> u32 {
    analyze_query(query).map(|m| m.depth).unwrap_or(0)
}

/// See [`compute_query_depth`].
pub fn compute_query_complexity(query: &str) -> u64 {
    analyze_query(query).map(|m| m.complexity).unwrap_or(0)
}

/// Checks that the query depth does not exceed `max_depth`.
/// Returns `Ok(())` if allowed, or an error message string.
pub fn check_query_depth(query: &str, max_depth: u32) -> Result<(), String> {
    let metrics = analyze_query(query).map_err(|e| format!("Invalid GraphQL query: {e}"))?;
    if metrics.depth > max_depth {
        return Err(format!(
            "Query depth limit exceeded: depth {} exceeds maximum {}",
            metrics.depth, max_depth
        ));
    }
    Ok(())
}

/// Checks that the query complexity does not exceed `max_complexity`.
/// Returns `Ok(())` if allowed, or an error message string.
pub fn check_query_complexity(query: &str, max_complexity: u64) -> Result<(), String> {
    let metrics = analyze_query(query).map_err(|e| format!("Invalid GraphQL query: {e}"))?;
    if metrics.complexity > max_complexity {
        return Err(format!(
            "Query complexity limit exceeded: score {} exceeds maximum {}",
            metrics.complexity, max_complexity
        ));
    }
    Ok(())
}

/// Caps a requested limit to MAX_PAGE_SIZE, which is also what a list without one gets.
/// Use for list/offset pagination.
#[inline]
pub fn cap_page_size(limit: Option<i64>) -> Option<i64> {
    Some(limit.unwrap_or(MAX_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_simple_query() {
        assert_eq!(analyze_query("{ apiVersion }").unwrap().depth, 1);
    }

    #[test]
    fn depth_nested() {
        assert_eq!(analyze_query("{ a { b { c } } }").unwrap().depth, 3);
    }

    #[test]
    fn depth_ignores_strings() {
        assert_eq!(
            analyze_query(r#"{ a(b: " { { { ") { c } }"#).unwrap().depth,
            2
        );
    }

    #[test]
    fn check_depth_ok() {
        assert!(check_query_depth("{ a { b } }", 3).is_ok());
    }

    #[test]
    fn check_depth_exceeded() {
        let err = check_query_depth("{ a { b { c { d } } } }", 2).unwrap_err();
        assert!(err.contains("exceeds maximum"));
    }

    #[test]
    fn cap_page_size_clamps() {
        assert_eq!(cap_page_size(Some(100)), Some(50));
        assert_eq!(cap_page_size(Some(10)), Some(10));
        assert_eq!(cap_page_size(None), Some(50));
    }

    #[test]
    fn complexity_simple_query() {
        assert_eq!(analyze_query("{ apiVersion }").unwrap().complexity, 1);
    }

    #[test]
    fn complexity_nested() {
        // depth 1 field: +1, depth 2 field: +2, depth 3 field: +3 -> 6
        assert_eq!(analyze_query("{ a { b { c } } }").unwrap().complexity, 6);
    }

    #[test]
    fn complexity_ignores_strings() {
        assert_eq!(
            analyze_query(r#"{ a(b: " { { { ") { c } }"#)
                .unwrap()
                .complexity,
            3
        );
    }

    #[test]
    fn check_complexity_ok() {
        assert!(check_query_complexity("{ a { b } }", 10).is_ok());
    }

    #[test]
    fn check_complexity_exceeded() {
        let err = check_query_complexity("{ a { b { c { d } } } }", 5).unwrap_err();
        assert!(err.contains("complexity"));
        assert!(err.contains("exceeds maximum"));
    }

    /// Aliasing the same field many times at one depth must scale complexity with the field
    /// count, not just the brace nesting — this is the width-blindness the brace-counter had.
    #[test]
    fn complexity_scales_with_aliased_field_width_not_just_depth() {
        let mut query = String::from("{ ");
        for i in 0..500 {
            query.push_str(&format!("a{i}: apiVersion "));
        }
        query.push('}');
        let metrics = analyze_query(&query).unwrap();
        assert_eq!(metrics.depth, 1);
        assert_eq!(metrics.complexity, 500);
        assert!(check_query_complexity(&query, DEFAULT_MAX_QUERY_COMPLEXITY).is_err());
    }

    #[test]
    fn complexity_counts_fields_reached_via_fragment_spread() {
        let query = "{ a { ...Frag } } fragment Frag on T { b c d }";
        let metrics = analyze_query(query).unwrap();
        // a@depth1 (+1) then b,c,d@depth2 via the spread (+2 each) -> 1 + 6 = 7
        assert_eq!(metrics.complexity, 7);
        assert_eq!(metrics.depth, 2);
    }

    #[test]
    fn fragment_cycle_does_not_infinite_loop() {
        let query = "{ ...A } fragment A on T { ...B } fragment B on T { ...A }";
        // Must terminate; exact score isn't the point, absence of a hang/stack overflow is.
        let metrics = analyze_query(query).unwrap();
        assert_eq!(metrics.complexity, 0);
    }

    #[test]
    fn backend_calls_grow_with_the_page_size() {
        let calls =
            |query: &str, variables| analyze_request(query, &variables).unwrap().backend_calls;
        let none = serde_json::Value::Null;
        let list = "query($s: S!, $n: String) { searchProduct(search: $s) { images { url } } }";
        let given = serde_json::json!({ "s": { "limit": "7" } });
        assert_eq!(calls(list, given), 1 + 7);
        assert_eq!(calls(list, none.clone()), 1 + 50);
        let list = "query($n: String) { searchProduct(search: { limit: $n }) { images { url } } }";
        assert_eq!(calls(list, serde_json::json!({ "n": "3" })), 1 + 3);
        assert_eq!(calls(list, serde_json::json!({ "n": "900" })), 1 + 50);
        let list = "{ searchProduct(search: { limit: \"2\" }) { ...F } } \
                    fragment F on Product { images { url } stockQuantity }";
        assert_eq!(calls(list, none.clone()), 1 + 2 * 2);
        let list = "{ ...Q } fragment Q on QueryRoot { searchProduct { images { url } } }";
        assert_eq!(calls(list, none), 1 + 50);
    }

    #[test]
    fn invalid_query_is_reported_not_silently_zero() {
        assert!(analyze_query("{ a ").is_err());
        assert!(check_query_depth("{ a ", 10).is_err());
    }
}
