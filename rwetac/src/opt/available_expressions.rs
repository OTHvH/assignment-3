use std::collections::{HashMap, HashSet};

use crate::opt::cfg::Cfg;
use crate::opt::facts::{self, FactDump};
use crate::opt::liveness::def_of_instr;
use crate::opt::solver::{Analysis, AnalysisResults, Direction, Solver};
use crate::wtac::wtac_ast as W;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Operator {
    Add,
    Sub,
    Mult,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Expression {
    op: Operator,
    left: W::Value,
    right: W::Value,
}

#[derive(Clone)]
struct AvailableExpressionsAnalysis {
    globals: HashSet<String>,
}

impl AvailableExpressionsAnalysis {
    fn new(cfg: &Cfg) -> Self {
        Self {
            globals: cfg.globals.keys().cloned().collect(),
        }
    }

    fn candidate(&self, instr: &W::Instruction) -> Option<Expression> {
        let W::Instruction::Binary {
            op,
            src1,
            src2,
            dst,
            t,
        } = instr
        else {
            return None;
        };
        if *t != W::WType::I64 {
            return None;
        }

        let op = match op {
            W::BinaryOp::Add => Operator::Add,
            W::BinaryOp::Sub => Operator::Sub,
            W::BinaryOp::Mult => Operator::Mult,
            _ => return None,
        };

        let W::Value::Var(name) = dst else {
            return None;
        };
        if self.globals.contains(name) || name == "__stack_pointer" {
            return None;
        }

        for operand in [src1, src2] {
            match operand {
                W::Value::Var(name)
                    if !self.globals.contains(name) && name != "__stack_pointer" => {}
                W::Value::Imm(_, W::WType::I64) => {}
                _ => return None,
            }
        }

        Some(Expression {
            op,
            left: src1.clone(),
            right: src2.clone(),
        })
    }
}

impl Analysis for AvailableExpressionsAnalysis {
    type Fact = Option<HashSet<Expression>>;

    fn direction() -> Direction {
        Direction::Forwards
    }

    fn initial_fact(&self) -> Self::Fact {
        Some(HashSet::new())
    }

    fn describe_fact(&self, fact: &Self::Fact) -> Vec<String> {
        fact.iter()
            .flatten()
            .map(|expr| {
                let op = match expr.op {
                    Operator::Add => W::BinaryOp::Add,
                    Operator::Sub => W::BinaryOp::Sub,
                    Operator::Mult => W::BinaryOp::Mult,
                };
                format!("{} {op} {}", expr.left, expr.right)
            })
            .collect()
    }

    fn init_facts(&self, cfg: &Cfg) -> (HashMap<usize, Self::Fact>, HashMap<usize, Self::Fact>) {
        let entry = cfg.get_entry();
        let mut reachable = HashSet::new();
        let mut pending = vec![entry];
        while let Some(block_id) = pending.pop() {
            if reachable.insert(block_id) {
                pending.extend(cfg.get_block(block_id).succs.iter().copied());
            }
        }

        let mut universe = HashSet::new();
        for &block_id in &reachable {
            let block = cfg.get_block(block_id);
            universe.extend(
                block
                    .instructions()
                    .filter_map(|instr| self.candidate(instr)),
            );
        }

        let mut in_facts = HashMap::new();
        for &block_id in cfg.blocks.keys() {
            let fact = if block_id == entry {
                self.initial_fact()
            } else if reachable.contains(&block_id) {
                Some(universe.clone())
            } else {
                None
            };
            in_facts.insert(block_id, fact);
        }
        let out_facts = in_facts.clone();
        (in_facts, out_facts)
    }

    fn flow(&self, in_fact: &Self::Fact, (_, instr): (usize, &W::Instruction)) -> Self::Fact {
        let mut out = in_fact.clone()?;

        if let Some(expr) = self.candidate(instr) {
            out.insert(expr);
        }
        if let Some(name) = def_of_instr(instr) {
            let written = W::Value::Var(name);
            out.retain(|expr| expr.left != written && expr.right != written);
        }

        Some(out)
    }

    fn combine(&self, facts: &[&Self::Fact]) -> Self::Fact {
        let mut incoming = facts.iter().filter_map(|fact| fact.as_ref());
        let mut common = incoming.next()?.clone();

        for other in incoming {
            common.retain(|expr| other.contains(expr));
        }

        Some(common)
    }
}

pub(super) fn dump_facts(cfg: &Cfg, all: bool) -> FactDump {
    let analysis = AvailableExpressionsAnalysis::new(cfg);
    let mut solver = Solver::new(cfg, analysis.clone());
    solver.solve();
    let results = solver.into_results();
    facts::collect(cfg, &analysis, &results, "available expressions", all)
}

struct ReusableResults<'a> {
    expressions: &'a AvailableExpressionsAnalysis,
    available: &'a AnalysisResults<AvailableExpressionsAnalysis>,
}

impl ReusableResults<'_> {
    fn candidate(&self, instr: &W::Instruction) -> Option<(Expression, String)> {
        let expr = self.expressions.candidate(instr)?;
        let W::Instruction::Binary { dst, .. } = instr else {
            return None;
        };
        let W::Value::Var(name) = dst else {
            return None;
        };
        if &expr.left == dst || &expr.right == dst {
            return None;
        }
        Some((expr, name.clone()))
    }
}

impl Analysis for ReusableResults<'_> {
    type Fact = Option<HashSet<(Expression, String)>>;

    fn direction() -> Direction {
        Direction::Forwards
    }

    fn initial_fact(&self) -> Self::Fact {
        Some(HashSet::new())
    }

    fn init_facts(&self, cfg: &Cfg) -> (HashMap<usize, Self::Fact>, HashMap<usize, Self::Fact>) {
        let entry = cfg.get_entry();
        let mut universe = HashSet::new();
        for (&block_id, block) in &cfg.blocks {
            if self.available.block_in(block_id).is_some() {
                universe.extend(
                    block
                        .instructions()
                        .filter_map(|instr| self.candidate(instr)),
                );
            }
        }

        let mut in_facts = HashMap::new();
        for &block_id in cfg.blocks.keys() {
            let fact = if block_id == entry {
                self.initial_fact()
            } else if self.available.block_in(block_id).is_some() {
                Some(universe.clone())
            } else {
                None
            };
            in_facts.insert(block_id, fact);
        }
        let out_facts = in_facts.clone();
        (in_facts, out_facts)
    }

    fn combine(&self, facts: &[&Self::Fact]) -> Self::Fact {
        let mut incoming = facts.iter().filter_map(|fact| fact.as_ref());
        let mut common = incoming.next()?.clone();
        for other in incoming {
            common.retain(|pair| other.contains(pair));
        }
        Some(common)
    }

    fn flow(&self, in_fact: &Self::Fact, (_, instr): (usize, &W::Instruction)) -> Self::Fact {
        let mut out = in_fact.clone()?;

        if let Some(name) = def_of_instr(instr) {
            let written = W::Value::Var(name.clone());
            out.retain(|(expr, holder)| {
                holder != &name && expr.left != written && expr.right != written
            });
        }

        if let Some(pair) = self.candidate(instr) {
            out.insert(pair);
        }

        Some(out)
    }
}

pub(super) fn eliminate_common_subexpressions(cfg: &mut Cfg) -> bool {
    let mut solver = Solver::new(cfg, AvailableExpressionsAnalysis::new(cfg));
    solver.solve();
    let available = solver.into_results();

    let expressions = AvailableExpressionsAnalysis::new(cfg);
    let mut solver = Solver::new(
        cfg,
        ReusableResults {
            expressions: &expressions,
            available: &available,
        },
    );
    solver.solve();
    let reusable = solver.into_results();

    let mut edits = Vec::new();
    for (&block_id, block) in &cfg.blocks {
        for (index, (id, instr)) in block.lab_instructions.iter().enumerate() {
            let Some(expr) = expressions.candidate(instr) else {
                continue;
            };
            if !available
                .instr_in(block_id, *id)
                .as_ref()
                .is_some_and(|fact| fact.contains(&expr))
            {
                continue;
            }

            let W::Instruction::Binary { dst, t, .. } = instr else {
                continue;
            };
            let Some(holder) = reusable.instr_in(block_id, *id).as_ref().and_then(|pairs| {
                pairs
                    .iter()
                    .filter_map(|(candidate, holder)| {
                        let eligible = candidate == &expr
                            && !matches!(dst, W::Value::Var(name) if name == holder);
                        eligible.then_some(holder)
                    })
                    .min()
                    .cloned()
            }) else {
                continue;
            };

            let copy = W::Instruction::Copy {
                src: W::Value::Var(holder),
                dst: dst.clone(),
                t: t.clone(),
            };
            edits.push((block_id, index, copy));
        }
    }

    let changed = !edits.is_empty();
    for (block_id, index, copy) in edits {
        cfg.get_block_mut(block_id).lab_instructions[index].1 = copy;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opt::cfg::{BasicBlock, get_instr_id};
    use crate::opt::solver::{AnalysisResults, Solver};

    fn add(dst: &str) -> W::Instruction {
        W::Instruction::Binary {
            op: W::BinaryOp::Add,
            src1: W::Value::Var("a".into()),
            src2: W::Value::Var("b".into()),
            dst: W::Value::Var(dst.into()),
            t: W::WType::I64,
        }
    }

    fn assign(dst: &str) -> W::Instruction {
        W::Instruction::Copy {
            src: W::Value::Imm(10, W::WType::I64),
            dst: W::Value::Var(dst.into()),
            t: W::WType::I64,
        }
    }

    fn test_cfg(bodies: &[&[W::Instruction]], edges: &[(usize, usize)]) -> Cfg {
        let mut cfg = Cfg::new("test".into(), &[], &[], vec![], &[]);
        assert_eq!(cfg.get_entry(), 0);
        for (index, body) in bodies.iter().enumerate() {
            let id = index + 1;
            cfg.blocks.insert(id, BasicBlock::new(id, body, &None));
        }
        for &(from, to) in edges {
            cfg.get_block_mut(from).update_succs(to);
            cfg.get_block_mut(to).update_preds(from);
        }
        cfg
    }

    fn solve(
        bodies: &[&[W::Instruction]],
        edges: &[(usize, usize)],
    ) -> AnalysisResults<AvailableExpressionsAnalysis> {
        let cfg = test_cfg(bodies, edges);
        let mut solver = Solver::new(&cfg, AvailableExpressionsAnalysis::new(&cfg));
        solver.solve();
        solver.into_results()
    }

    #[test]
    fn straight_line_generation_and_reassignment() {
        let result = solve(&[&[add("x"), add("y"), assign("a")]], &[(0, 1)]);
        let empty = Some(HashSet::new());
        assert_eq!(result.block_in(1), &empty);
        let generated = result.instr_out(1, get_instr_id(1, 0));
        assert_eq!(generated.as_ref().unwrap().len(), 1);
        assert_eq!(result.instr_in(1, get_instr_id(1, 1)), generated);
        assert_eq!(result.instr_out(1, get_instr_id(1, 2)), &empty);
    }

    #[test]
    fn cross_block_and_self_overwrite() {
        let result = solve(&[&[add("x")], &[add("a")]], &[(0, 1), (1, 2)]);
        let generated = result.block_out(1);
        assert_eq!(generated.as_ref().unwrap().len(), 1);
        assert_eq!(result.instr_in(2, get_instr_id(2, 0)), generated);
        assert_eq!(
            result.instr_out(2, get_instr_id(2, 0)),
            &Some(HashSet::new())
        );
    }

    #[test]
    fn join_requires_the_expression_on_both_branches() {
        let edges = [(0, 1), (0, 2), (1, 3), (2, 3)];
        let both = solve(&[&[add("x")], &[add("y")], &[]], &edges);
        assert_eq!(both.block_in(3).as_ref().unwrap().len(), 1);
        assert_eq!(both.block_in(3), both.block_out(1));

        let one = solve(&[&[add("x")], &[], &[]], &edges);
        assert_eq!(one.block_in(3), &Some(HashSet::new()));
    }

    #[test]
    fn loop_back_edge_preserves_or_kills_the_expression() {
        let edges = [(0, 1), (1, 2), (2, 3), (3, 2)];
        let unchanged = solve(&[&[add("x")], &[], &[]], &edges);
        let empty = Some(HashSet::new());
        assert_eq!(unchanged.block_in(0), &empty);
        assert_eq!(unchanged.block_out(0), &empty);
        assert_eq!(unchanged.block_in(2).as_ref().unwrap().len(), 1);
        assert_eq!(unchanged.block_in(2), unchanged.block_out(1));

        let changed = solve(&[&[add("x")], &[], &[assign("a")]], &edges);
        assert_eq!(changed.block_in(2), &empty);
    }

    #[test]
    fn unreachable_predecessors_do_not_supply_or_remove_facts() {
        let result = solve(
            &[&[add("x")], &[assign("a"), add("y")], &[], &[]],
            &[(0, 1), (1, 3), (2, 3), (2, 4)],
        );
        assert_eq!(result.block_in(2), &None);
        assert_eq!(result.instr_out(2, get_instr_id(2, 1)), &None);
        assert_eq!(result.block_in(4), &None);
        assert_eq!(result.block_in(3).as_ref().unwrap().len(), 1);
        assert_eq!(result.block_in(3), result.block_out(1));
    }

    #[test]
    fn cse_rewrites_within_and_across_blocks_and_converges() {
        let mut cfg = test_cfg(&[&[add("z"), add("m")], &[add("out")]], &[(0, 1), (1, 2)]);
        let (id, redundant) = &cfg.get_block(2).lab_instructions[0];
        let id = *id;
        println!("Before, block 2, instruction {id}: {}", redundant);

        assert!(eliminate_common_subexpressions(&mut cfg));
        assert!(matches!(
            &cfg.get_block(1).lab_instructions[1].1,
            W::Instruction::Copy { src: W::Value::Var(src), .. } if src == "z"
        ));
        let (after_id, replacement) = &cfg.get_block(2).lab_instructions[0];
        assert_eq!(*after_id, id);
        println!("After, block 2, instruction {id}: {}", replacement);
        assert!(matches!(
            replacement,
            W::Instruction::Copy {
                src: W::Value::Var(src),
                dst: W::Value::Var(dst),
                t: W::WType::I64,
            } if src == "m" && dst == "out"
        ));
        assert!(!eliminate_common_subexpressions(&mut cfg));
    }

    #[test]
    fn cse_skips_invalidated_and_self_copies() {
        for written in ["a", "x"] {
            let mut cfg = test_cfg(
                &[&[add("x"), assign(written)], &[add("out")]],
                &[(0, 1), (1, 2)],
            );
            assert!(
                !eliminate_common_subexpressions(&mut cfg),
                "write to {written}"
            );
        }

        for dst in ["a", "x"] {
            let mut cfg = test_cfg(&[&[add(dst), add("x")]], &[(0, 1)]);
            assert!(
                !eliminate_common_subexpressions(&mut cfg),
                "first destination {dst}"
            );
        }
    }

    #[test]
    fn cse_requires_a_common_holder_at_the_join() {
        let edges = [(0, 1), (0, 2), (1, 3), (2, 3)];
        for (right_dst, changed) in [(None, false), (Some("y"), false), (Some("x"), true)] {
            let right: Vec<_> = right_dst.into_iter().map(add).collect();
            let mut cfg = test_cfg(&[&[add("x")], &right, &[add("out")]], &edges);
            assert_eq!(eliminate_common_subexpressions(&mut cfg), changed);
            if changed {
                assert!(matches!(
                    &cfg.get_block(3).lab_instructions[0].1,
                    W::Instruction::Copy { src: W::Value::Var(src), .. } if src == "x"
                ));
            }
        }
    }

    #[test]
    fn cse_uses_loop_invariant_holders_only_in_reachable_blocks() {
        let edges = [(0, 1), (1, 2), (2, 3), (3, 2)];
        for overwritten in [None, Some("a"), Some("x")] {
            let latch: Vec<_> = overwritten.into_iter().map(assign).collect();
            let mut cfg = test_cfg(
                &[&[add("x")], &[add("out")], &latch, &[add("y"), add("z")]],
                &edges,
            );
            assert_eq!(
                eliminate_common_subexpressions(&mut cfg),
                overwritten.is_none()
            );
            assert!(matches!(
                &cfg.get_block(4).lab_instructions[1].1,
                W::Instruction::Binary { .. }
            ));
        }
    }
}
