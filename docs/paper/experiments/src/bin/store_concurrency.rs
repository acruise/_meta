use control_plane::*;
use std::sync::Arc;
const DROP_ALL: &str = "drop table if exists epoch_entity_type_selections, epoch_entity_selections, epochs, entity_edges, entity_versions, entities, entity_type_edges, entity_type_versions, entity_types cascade";

async fn fresh(url: &str) -> Arc<ControlPlaneStore> {
    let s = ControlPlaneStore::connect(url).unwrap();
    s.pool().get().await.unwrap().batch_execute(DROP_ALL).await.unwrap();
    s.migrate().await.unwrap();
    Arc::new(s)
}

#[tokio::main(flavor = "multi_thread", worker_threads = 8)]
async fn main() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    // C1: concurrent appends to one entity
    let s = fresh(&url).await;
    let t = TypeId::new("t"); s.create_type(&t).await.unwrap();
    let tv = s.put_type_version(&t, b"schema", "raw").await.unwrap();
    let e = EntityId::new("e"); s.create_entity(&e, &t).await.unwrap();
    let (mut ok, mut err) = (0, 0);
    for _round in 0..50 {
        let hs: Vec<_> = (0..16).map(|i| { let s = s.clone(); let e = e.clone(); tokio::spawn(async move { s.put_version(&e, format!("w{i}").as_bytes(), tv).await }) }).collect();
        for h in hs { match h.await.unwrap() { Ok(_) => ok += 1, Err(_) => err += 1 } }
    }
    println!("C1 concurrent put_version, 50 rounds x 16 writers: {ok} committed, {err} failed");
    // C2: concurrent epoch cuts
    let (mut ok, mut err) = (0, 0);
    for _round in 0..50 {
        let hs: Vec<_> = (0..8).map(|_| { let s = s.clone(); tokio::spawn(async move { s.cut_epoch().await }) }).collect();
        for h in hs { match h.await.unwrap() { Ok(_) => ok += 1, Err(_) => err += 1 } }
    }
    println!("C2 concurrent cut_epoch, 50 rounds x 8 cutters: {ok} committed, {err} failed");
    // C3: torn publish. A publish writes A then B with the same payload; an epoch is coherent iff A and B carry the same payload.
    let s = fresh(&url).await;
    s.create_type(&t).await.unwrap();
    let tv = s.put_type_version(&t, b"schema", "raw").await.unwrap();
    let (a, b) = (EntityId::new("a"), EntityId::new("b"));
    s.create_entity(&a, &t).await.unwrap(); s.create_entity(&b, &t).await.unwrap();
    s.put_version(&a, b"0", tv).await.unwrap(); s.put_version(&b, b"0", tv).await.unwrap();
    let w = { let s = s.clone(); let (a, b) = (a.clone(), b.clone()); tokio::spawn(async move {
        for i in 1..=2000 { let p = format!("{i}"); s.put_version(&a, p.as_bytes(), tv).await.unwrap(); s.put_version(&b, p.as_bytes(), tv).await.unwrap(); } }) };
    let mut epochs = Vec::new();
    while !w.is_finished() { if let Ok(ep) = s.cut_epoch().await { epochs.push(ep); } }
    let mut torn = 0;
    for ep in &epochs {
        let c = s.read_closure(*ep, &a).await.unwrap();
        let ca = c.entities.iter().find(|r| r.entity_id == a).unwrap().content.clone();
        let cb = s.read_closure(*ep, &b).await.unwrap();
        let cb = cb.entities.iter().find(|r| r.entity_id == b).unwrap().content.clone();
        if ca != cb { torn += 1; }
    }
    println!("C3 two-entity publish vs concurrent cuts: {} epochs, {} torn", epochs.len(), torn);
    // C4: floating edge to an entity with no versions
    let x = EntityId::new("x"); let y = EntityId::new("y");
    s.create_entity(&x, &t).await.unwrap(); s.create_entity(&y, &t).await.unwrap();
    let xv = s.put_version(&x, b"x1", tv).await.unwrap();
    let edge = s.add_edge((&x, xv), &y, Ref::Floating).await;
    let ep = s.cut_epoch().await.unwrap();
    println!("C4 floating edge to versionless entity: add_edge {:?}; read_closure -> {:?}", edge.is_ok(), s.read_closure(ep, &x).await.map(|c| c.entities.len()).map_err(|e| e.to_string()));

    // C3b: the same publish inside one transaction (the proposed publish unit)
    let s = fresh(&url).await;
    s.create_type(&t).await.unwrap();
    let tv = s.put_type_version(&t, b"schema", "raw").await.unwrap();
    s.create_entity(&a, &t).await.unwrap(); s.create_entity(&b, &t).await.unwrap();
    s.put_version(&a, b"0", tv).await.unwrap(); s.put_version(&b, b"0", tv).await.unwrap();
    let w = { let s = s.clone(); tokio::spawn(async move {
        let mut c = s.pool().get().await.unwrap();
        for i in 1..=2000 { let p = format!("{i}"); let tx = c.transaction().await.unwrap();
            for id in ["a", "b"] { tx.execute("insert into entity_versions (entity_id, version_id, content, type_id, type_version_id) select $1, coalesce((select max(version_id) from entity_versions where entity_id = $1), 0) + 1, $2, e.type_id, $3 from entities e where e.id = $1", &[&id, &p.as_bytes(), &tv.0]).await.unwrap(); }
            tx.commit().await.unwrap(); } }) };
    let mut epochs = Vec::new();
    while !w.is_finished() { if let Ok(ep) = s.cut_epoch().await { epochs.push(ep); } }
    let mut torn = 0;
    for ep in &epochs {
        let ca = s.read_closure(*ep, &a).await.unwrap().entities.iter().find(|r| r.entity_id == a).unwrap().content.clone();
        let cb = s.read_closure(*ep, &b).await.unwrap().entities.iter().find(|r| r.entity_id == b).unwrap().content.clone();
        if ca != cb { torn += 1; }
    }
    println!("C3b transactional publish vs concurrent cuts: {} epochs, {} torn", epochs.len(), torn);
}
