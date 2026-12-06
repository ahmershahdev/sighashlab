use sighashlab::template::{build_template, Candidate, TemplateError};

fn candidate(id: u8, fee: u64, parents: &[u8]) -> Candidate {
    Candidate {
        txid: [id; 32],
        fee,
        weight: 400,
        parents: parents.iter().map(|id| [*id; 32]).collect(),
    }
}

#[test]
fn child_pays_for_parent_under_weight_limit() {
    let pool = [
        candidate(1, 100, &[]),
        candidate(2, 2100, &[1]),
        candidate(3, 900, &[]),
    ];
    let template = build_template(&pool, 800).unwrap();
    assert_eq!(template.transactions, [[1; 32], [2; 32]]);
    assert_eq!(template.fee, 2200);
    assert_eq!(template.weight, 800);
    assert_eq!(build_template(&pool, 400).unwrap().transactions, [[3; 32]]);
}

#[test]
fn rejects_invalid_parent_graphs() {
    assert_eq!(
        build_template(&[candidate(1, 100, &[2])], 800),
        Err(TemplateError::MissingParent)
    );
    assert_eq!(
        build_template(&[candidate(1, 100, &[2]), candidate(2, 100, &[1])], 800),
        Err(TemplateError::DependencyCycle)
    );
}

#[test]
fn rejects_duplicate_ids_and_zero_weight() {
    let mut zero = candidate(1, 100, &[]);
    zero.weight = 0;
    assert_eq!(build_template(&[zero], 800), Err(TemplateError::ZeroWeight));
    assert_eq!(
        build_template(&[candidate(1, 100, &[]), candidate(1, 200, &[])], 800),
        Err(TemplateError::DuplicateTransaction)
    );
}

#[test]
fn shared_ancestor_is_counted_once() {
    let pool = [
        candidate(1, 100, &[]),
        candidate(2, 100, &[1]),
        candidate(3, 100, &[1]),
        candidate(4, 10_000, &[2, 3]),
    ];
    let result = build_template(&pool, 1600).unwrap();
    assert_eq!(result.transactions, [[1; 32], [2; 32], [3; 32], [4; 32]]);
    assert_eq!(result.fee, 10_300);
}
