use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub txid: [u8; 32],
    pub fee: u64,
    pub weight: u32,
    pub parents: Vec<[u8; 32]>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Template {
    pub transactions: Vec<[u8; 32]>,
    pub fee: u128,
    pub weight: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TemplateError {
    DuplicateTransaction,
    ZeroWeight,
    MissingParent,
    DependencyCycle,
}

fn package(
    id: [u8; 32],
    candidates: &BTreeMap<[u8; 32], &Candidate>,
    selected: &BTreeSet<[u8; 32]>,
) -> Result<Vec<[u8; 32]>, TemplateError> {
    let mut stack = vec![(id, false)];
    let mut visiting = BTreeSet::new();
    let mut finished = BTreeSet::new();
    let mut order = Vec::new();
    while let Some((id, expanded)) = stack.pop() {
        if selected.contains(&id) || finished.contains(&id) {
            continue;
        }
        if expanded {
            visiting.remove(&id);
            finished.insert(id);
            order.push(id);
        } else {
            if !visiting.insert(id) {
                return Err(TemplateError::DependencyCycle);
            }
            let candidate = candidates.get(&id).ok_or(TemplateError::MissingParent)?;
            stack.push((id, true));
            stack.extend(
                candidate
                    .parents
                    .iter()
                    .rev()
                    .map(|parent| (*parent, false)),
            );
        }
    }
    Ok(order)
}

/// Selects candidates greedily by the fee per virtual byte of their unselected ancestor package.
/// Supply only unconfirmed parents in the candidate set. Reserve coinbase and header weight first.
pub fn build_template(
    candidates: &[Candidate],
    weight_limit: u32,
) -> Result<Template, TemplateError> {
    let mut pool = BTreeMap::new();
    for candidate in candidates {
        if candidate.weight == 0 {
            return Err(TemplateError::ZeroWeight);
        }
        if pool.insert(candidate.txid, candidate).is_some() {
            return Err(TemplateError::DuplicateTransaction);
        }
    }
    let mut template = Template {
        transactions: Vec::new(),
        fee: 0,
        weight: 0,
    };
    let mut selected = BTreeSet::new();
    loop {
        let mut best = None;
        for id in pool.keys().filter(|id| !selected.contains(*id)) {
            let order = package(*id, &pool, &selected)?;
            let mut fee = 0u128;
            let mut weight = 0u64;
            let mut vsize = 0u64;
            for item in order.iter().map(|id| pool[id]) {
                fee += u128::from(item.fee);
                weight += u64::from(item.weight);
                vsize += u64::from(item.weight.div_ceil(4));
            }
            if weight > u64::from(weight_limit - template.weight) {
                continue;
            }
            if best.as_ref().is_none_or(|(_, old_fee, old_vsize, _)| {
                fee * u128::from(*old_vsize) > *old_fee * u128::from(vsize)
            }) {
                best = Some((order, fee, vsize, weight as u32));
            }
        }
        let Some((order, fee, _, weight)) = best else {
            return Ok(template);
        };
        selected.extend(&order);
        template.transactions.extend(order);
        template.fee += fee;
        template.weight += weight;
    }
}
