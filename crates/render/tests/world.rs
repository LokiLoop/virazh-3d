//! World-mesh budget regression test: every track builds within a sane vertex/triangle
//! budget (static world geometry is uploaded once, so this guards accidental blow-ups).
use virazh_render::mesh::build_world;
use virazh_sim::Track;

#[test]
fn world_budget() {
    let mut worst_v = 0usize;
    let mut worst_t = 0usize;
    let mut total_ms = 0u128;
    for id in 0..23 {
        let t = Track::map(id);
        let t0 = std::time::Instant::now();
        let m = build_world(&t);
        let ms = t0.elapsed().as_millis();
        total_ms += ms;
        let v = m.verts.len();
        let tris = m.idx.len() / 3;
        worst_v = worst_v.max(v);
        worst_t = worst_t.max(tris);
        println!("track {:2} {} verts={:6} tris={:6} build={}ms", id, t.name, v, tris, ms);
    }
    println!("worst verts={worst_v} tris={worst_t} total={total_ms}ms");
    assert!(worst_v < 260_000, "world vertex budget exceeded: {worst_v}");
    assert!(worst_t < 300_000, "world triangle budget exceeded: {worst_t}");
}
