//! Format 20 stores each Trochus as an aggregate of three real snails.

pub const NOTE: &str = "format 20 upgraded to 21: every trochus that stood for three real snails becomes three one-snail foragers at the same place, with fresh ids for the two clones; structure and reserve are divided equally and all other state and matter stay unchanged";

pub fn upgrade(mut w: crate::save::v21::World) -> crate::save::v21::World {
    let trochus = crate::animal::species::built_in_animals()
        .iter()
        .position(|d| d.name == "trochus")
        .map(|i| i as u16);
    let old = std::mem::take(&mut w.animals.foragers);
    for mut f in old {
        if Some(f.a.species) != trochus {
            w.animals.foragers.push(f);
            continue;
        }
        f.a.c /= 3.0;
        f.a.reserve /= 3.0;
        let original = f.clone();
        w.animals.foragers.push(original);
        for _ in 0..2 {
            let mut clone = f.clone();
            clone.a.id = w.animals.next_id;
            w.animals.next_id += 1;
            w.animals.foragers.push(clone);
        }
    }
    w
}
