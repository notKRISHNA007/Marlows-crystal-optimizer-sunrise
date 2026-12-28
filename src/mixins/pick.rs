// Level.getEntities: a hidden crystal has a box nothing meets, only while the pick looks past it.
fn marlow_pick(crystal: &Crystal, bounds: Aabb) -> Aabb {
    if mod_marlowcrystal::crystals::is_seen_past(crystal.id, crystal.join.get()) {
        let nowhere = Vec3::new(1.0e30, 1.0e30, 1.0e30);
        return Aabb::new(nowhere, nowhere);
    }
    bounds
}
