//! Query-time graph derived from the authoritative store. No persisted index.
//! Only readable vertices participate: hidden vertices cannot leak via paths,
//! counts, distance, or dependency names. Policy must come from the service.
use alloc::{collections::{BTreeMap, BTreeSet, VecDeque}, vec::Vec};
use crate::{Error, semantic::{Reference, Value}, store::Store};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Impact {
    pub id: u64,
    /// Shortest visible live path to the changed object.
    pub distance: usize,
}

/// Current live references propagate potential impact. Pinned references and
/// schema bindings deliberately do not. This is reachability, not evaluation
/// of derived expressions; cycles are allowed and visited only once.
/// Output order is breadth-first, with ascending IDs within each adjacency.
/// The changed object itself is never included.
pub fn impact(store: &Store, target: u64, readable: impl Fn(u64) -> bool)
    -> Result<Vec<Impact>, Error>
{
    if !readable(target) { return Err(Error::Denied); }
    if store.get(target).is_none() { return Err(Error::NotFound); }

    // Reverse adjacency is ephemeral, O(V + E) storage. The set also removes
    // duplicate references from the same object to a target.
    let mut incoming: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for (&id, object) in &store.objects {
        if !readable(id) { continue; }
        for value in object.latest().properties.values() {
            if let Value::Reference(r) = value {
                if r.revision == 0 && readable(r.id) {
                    incoming.entry(r.id).or_default().insert(id);
                }
            }
        }
    }

    let mut seen = BTreeSet::from([target]);
    let mut queue = VecDeque::from([(target, 0usize)]);
    let mut result = Vec::new();
    while let Some((id, distance)) = queue.pop_front() {
        if let Some(dependents) = incoming.get(&id) {
            for &dependent in dependents {
                if seen.insert(dependent) {
                    let distance = distance + 1;
                    result.push(Impact { id: dependent, distance });
                    queue.push_back((dependent, distance));
                }
            }
        }
    }
    Ok(result)
}

/// Inspect a reference on a specific source revision, authorizing both ends
/// before returning the resolved target. An unreadable target is indistinguishable
/// from other denied targets, even if the reference is pinned.
pub fn resolve_property<'a>(
    store: &'a Store, source: Reference, key: &str, readable: impl Fn(u64) -> bool,
) -> Result<(u64, &'a crate::store::Revision), Error> {
    if !readable(source.id) { return Err(Error::Denied); }
    let (_, rev) = crate::semantic::resolve(store, source)?;
    let Value::Reference(target) = rev.properties.get(key).ok_or(Error::NotFound)? else {
        return Err(Error::Malformed);
    };
    if !readable(target.id) { return Err(Error::Denied); }
    crate::semantic::resolve(store, *target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journal, semantic::Properties, store::{Change, Record}};
    fn rec(change: Change) -> Record { Record { stamp: None,  principal: 2, change } }
    fn edge(id: u64, base: u64, targets: &[(u64,u64)]) -> Record {
        let properties: Properties = targets.iter().enumerate().map(|(i, &(id, revision))|
            (alloc::format!("ref{i}"), Value::Reference(Reference { id, revision }))
        ).collect();
        rec(Change::Properties { id, base, properties })
    }
    fn fixture() -> (Store, Vec<u8>) {
        let mut store = Store::default();
        let mut records = Vec::new();
        for id in 1..=7 {
            records.push(rec(Change::Create { id, name: alloc::format!("Object {id}"), text: alloc::format!("Text {id}") }));
        }
        // Diamond, duplicate edge, cycle, historical branch and disconnected node.
        records.extend([
            edge(2,1,&[(1,0),(1,0)]), edge(3,1,&[(1,0)]),
            edge(4,1,&[(2,0),(3,0)]), edge(1,1,&[(4,0)]),
            edge(5,1,&[(1,1)]), edge(6,1,&[(5,0)]),
        ]);
        let mut bytes = Vec::new();
        let mut head = [0;32];
        for record in records {
            let (frame,next) = journal::frame(&head,&record);
            bytes.extend(frame); head=next;
            store.apply(record).unwrap();
        }
        (store, bytes)
    }
    #[test]
    fn transitive_impact_deduplicates_cycles_and_ignores_pins() {
        let (store, bytes) = fixture();
        let want = alloc::vec![Impact{id:2,distance:1},Impact{id:3,distance:1},Impact{id:4,distance:2}];
        assert_eq!(impact(&store,1, |_|true).unwrap(),want);
        let recovered = journal::replay(&bytes).unwrap();
        assert_eq!(impact(&recovered.store,1, |_|true).unwrap(),want);
        assert_eq!(impact(&store,7, |_|true).unwrap(),Vec::new());
    }
    #[test]
    fn hidden_paths_do_not_leak_and_shortest_visible_path_survives() {
        let (store,_) = fixture();
        assert_eq!(impact(&store,1, |id|id!=2).unwrap(),
            alloc::vec![Impact{id:3,distance:1},Impact{id:4,distance:2}]);
        assert!(impact(&store,1, |id|id!=2&&id!=3).unwrap().is_empty());
        assert_eq!(impact(&store,1, |id|id!=1),Err(Error::Denied));
        assert_eq!(impact(&store,99, |_|false),Err(Error::Denied));
        assert_eq!(impact(&store,99, |_|true),Err(Error::NotFound));
    }
    #[test]
    fn resolution_checks_both_ends_and_exact_revision() {
        let (store,_) = fixture();
        let source=Reference{id:5,revision:0};
        let (rev,value)=resolve_property(&store,source,"ref0", |_|true).unwrap();
        assert_eq!(rev,1);
        assert_eq!(value.text.as_str(), "Text 1");
        assert_eq!(resolve_property(&store,source,"ref0", |id|id!=1),Err(Error::Denied));
        assert_eq!(resolve_property(&store,source,"ref0", |id|id!=5),Err(Error::Denied));
        assert_eq!(resolve_property(&store,Reference{id:2,revision:1},"ref0", |_|true),Err(Error::NotFound));
    }
    #[test]
    fn replacing_edges_changes_impact_without_rewriting_history() {
        let (mut store,_) = fixture();
        store.apply(edge(2,2,&[])).unwrap();
        store.apply(edge(3,2,&[])).unwrap();
        assert!(impact(&store,1, |_|true).unwrap().is_empty());
        assert_eq!(resolve_property(&store,Reference{id:2,revision:2},"ref0", |_|true).unwrap().0,2);
    }
}
