//! Corals: where they stand, what they are made of, and their records.
//!
//! Corals live on the fine grid (cells of 3 mm) on top of a layer's environment grid. The
//! environment grid never changes for them: a coral cell is a mark in `Occupancy`, and only
//! water can hold one. No coral cell has a slot.

pub mod anemone;
pub mod body;
pub mod brain;
pub mod controller;
pub mod rule;
pub mod breed;
pub mod drift;
pub mod frag;
pub mod needs;
pub mod place;
pub mod reef_rock;
pub mod sheet;
pub mod skeleton;
pub mod soft;
pub mod species;

use serde::{Deserialize, Serialize};

use crate::coral::controller::CoralBehaviour;
use crate::config::{FINE, FINE_M, HEIGHT_FINE, Layer, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::inventory::{Elements, Ledger, biomass_elements};
use crate::light::{N_BANDS, Opaque, gaussian_bands};
use crate::net::Net;
use crate::params::Params;
pub use species::{BodyPlan, SpeciesDef};

/// What a fine cell holds besides the water of its environment cell.
pub const FREE: u8 = 0;
/// Skeleton of a living stony coral, with tissue where it touches water.
pub const CORAL: u8 = 3;
/// A soft coral's stalk.
pub const SOFT: u8 = 4;
/// Skeleton of a dead stony coral.
pub const DEAD: u8 = 5;

/// What stands in the water of one layer, on fine cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Occupancy {
    pub w: usize,
    pub h: usize,
    kind: Vec<u8>,
}

impl Occupancy {
    /// Nothing anywhere, on `w` by `h` fine cells.
    pub fn new(w: usize, h: usize) -> Occupancy {
        Occupancy { w, h, kind: vec![FREE; w * h] }
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.kind[y * self.w + x]
    }

    /// Marks the fine cell (x, y). `grid` is the layer's environment grid: coral stands in
    /// water only.
    pub fn set(&mut self, grid: &Grid, x: usize, y: usize, kind: u8) {
        assert!(grid.kind(x / FINE, y / FINE) == CellKind::Water, "coral stands in water only");
        self.kind[y * self.w + x] = kind;
    }

    /// Whether the environment cell (ex, ey) is filled: at least 2 of its 4 fine cells are
    /// taken.
    pub fn filled(&self, ex: usize, ey: usize) -> bool {
        let mut taken = 0;
        for dy in 0..FINE {
            for dx in 0..FINE {
                taken += usize::from(self.get(ex * FINE + dx, ey * FINE + dy) != FREE);
            }
        }
        taken >= 2
    }

    /// Whether no fine cell is taken.
    pub fn is_empty(&self) -> bool {
        self.kind.iter().all(|k| *k == FREE)
    }
}

/// A layer as corals see it: the environment grid and what stands in its water, on fine cells.
#[derive(Clone, Copy)]
pub struct Fine<'a> {
    pub grid: &'a Grid,
    pub occ: &'a Occupancy,
}

impl Fine<'_> {
    fn env(&self, x: usize, y: usize) -> CellKind {
        self.grid.kind(x / FINE, y / FINE)
    }

    /// Open water: the environment cell is water and nothing stands in the fine cell.
    pub fn is_water(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Water && self.occ.get(x, y) == FREE
    }

    pub fn is_rock(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Rock
    }

    pub fn is_sand(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Sand
    }

    pub fn in_bounds(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.occ.w && (y as usize) < self.occ.h
    }
}

impl Opaque for Fine<'_> {
    fn w(&self) -> usize {
        self.occ.w
    }
    fn h(&self) -> usize {
        self.occ.h
    }
    fn solid(&self, x: usize, y: usize) -> bool {
        !self.is_water(x, y)
    }
}

/// What a host pigment does to light, per band: its absorption in m² per mol of host carbon
/// (a bell at `absorb_nm`, its largest band equal to `peak_m2_per_mol_c`), and the share of
/// its glow that falls in each band (a bell at `emit_nm`, summing to 1; all zero for a
/// pigment that does not glow).
pub fn pigment_bands(pg: &species::HostPigment) -> ([f32; N_BANDS], [f32; N_BANDS]) {
    let bell = gaussian_bands(pg.absorb_nm, pg.absorb_width_nm);
    let top = bell.iter().cloned().fold(0.0, f64::max);
    let absorb = bell.map(|v| if top > 0.0 { (v / top * pg.peak_m2_per_mol_c) as f32 } else { 0.0 });
    let mut emit = [0.0f32; N_BANDS];
    if pg.quantum_yield > 0.0 {
        let bell = gaussian_bands(pg.emit_nm, pg.emit_width_nm);
        let total: f64 = bell.iter().sum();
        if total > 0.0 {
            emit = bell.map(|v| (v / total) as f32);
        }
    }
    (absorb, emit)
}

/// Light on its way through the host's tissue to the symbionts: what passes the host's
/// pigments and what they absorb, per band. The two add up to `light`. `host_c_m2` is the
/// host's carbon per m² of tissue the light goes through.
pub fn screen(
    light: &[f32; N_BANDS],
    pigments: &[species::HostPigment],
    host_c_m2: f64,
) -> ([f32; N_BANDS], [f32; N_BANDS]) {
    let mut depth = [0.0f64; N_BANDS];
    for pg in pigments {
        let (absorb, _) = pigment_bands(pg);
        for b in 0..N_BANDS {
            depth[b] += absorb[b] as f64 * host_c_m2;
        }
    }
    let passed: [f32; N_BANDS] = std::array::from_fn(|b| (light[b] as f64 * (-depth[b]).exp()) as f32);
    let absorbed = std::array::from_fn(|b| light[b] - passed[b]);
    (passed, absorbed)
}

/// One fine cell of a colony. Tissue in mol C; zero for a cell that touches no water.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoralCell {
    pub x: u16,
    pub y: u16,
    pub host_c: f64,
    pub sym_c: f64,
    /// How far the polyps are out, 0 to 1.
    pub ext: f32,
    /// What is left of the last touch, 0 to 1.
    pub touch: f32,
    pub stress: f32,
    /// The light of the last day or so, µmol photons per m² per s.
    pub light_mean: f32,
    pub pulse: f32,
    /// The symbionts' pigment as a share of their full pigment (photoacclimation, `body`
    /// rule 4b), `coral.pigment_min` to 1.
    pub pigment: f32,
}

/// The growing end of a branch. Position in fine cells; the angle in radians, 0 = straight up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tip {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub since_fork: f32,
    pub live: bool,
}

/// One step of a soft coral's stalk: its centre fine cell, and whether its side cells lie
/// left and right of it (the stalk runs up or down there) or above and below (it runs
/// sideways).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StalkStep {
    pub x: u16,
    pub y: u16,
    pub upright: bool,
}

/// A soft coral's stalk: a path of steps from its foot on the rock to its far end, where the
/// polyps sit. It grows at the far end and shrinks from there; its cells do not move.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stalk {
    /// From the foot outward; never empty while the stalk exists.
    pub steps: Vec<StalkStep>,
    /// The far end's place in fine cells, not rounded: the next step starts from it.
    pub tip: (f32, f32),
    /// The direction of the next step, radians, 0 = straight up, positive to the right.
    pub angle: f32,
}

impl Stalk {
    /// How many steps the stalk is long.
    pub fn height(&self) -> usize {
        self.steps.len()
    }

    /// The centre of the stalk's foot.
    pub fn foot(&self) -> (u16, u16) {
        self.steps.first().map_or((0, 0), |s| (s.x, s.y))
    }

    /// The centre of the stalk's far end.
    pub fn far_end(&self) -> (u16, u16) {
        self.steps.last().map_or((0, 0), |s| (s.x, s.y))
    }

    /// A stalk straight up, `height` steps high, `width` cells wide with its left foot cell at
    /// (x, base_y): the only shape stalks had before format 8, and the shape of a frag's.
    pub fn upright(x: u16, base_y: u16, height: u16, width: usize) -> Stalk {
        let cx = x + (width / 2) as u16;
        // (a stalk higher than its foot is deep stays at the top row: such a one is refused by
        // whoever checks its cells against the tank)
        let steps = (0..height).map(|i| StalkStep { x: cx, y: base_y.saturating_sub(i), upright: true }).collect();
        Stalk { steps, tip: (cx as f32, (base_y + 1).saturating_sub(height.max(1)) as f32), angle: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colony {
    pub id: u32,
    /// Index into `Corals::species`.
    pub species: u16,
    /// Index into the species' colour forms.
    pub form: u8,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub layer: Layer,
    pub behaviour: CoralBehaviour,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    /// How deep the colony reaches into its layer, m.
    pub depth_m: f64,
    /// Stored carbohydrate, mol C.
    pub reserve_c: f64,
    /// Skeleton, mol CaCO3.
    pub skeleton_mol: f64,
    pub alive: bool,
    /// Simulation step of the most recent brooding spawn (0 if never spawned).
    #[serde(default)]
    pub last_spawn_step: u64,
}

/// Grams of CaCO3 per mol.
pub const CACO3_G_PER_MOL: f64 = 100.0869;

impl Colony {
    /// New surface cells start with a small host-tissue seed taken from the nearest donor cell
    /// that carries host tissue so no new cell is left bare while receiving symbionts. Nothing
    /// is made: host carbon moves between cells of the same colony.
    pub fn seed_host(&mut self, first_new: usize, full_host: f64, takes: impl Fn(&CoralCell) -> bool) {
        if full_host <= 0.0 {
            return;
        }
        for n in first_new..self.cells.len() {
            if self.cells[n].host_c > 0.0 || !takes(&self.cells[n]) {
                continue;
            }
            let (x, y) = (self.cells[n].x as i64, self.cells[n].y as i64);
            let donor = (0..self.cells.len()).filter(|k| *k != n && self.cells[*k].host_c > 0.0).min_by_key(|k| {
                let c = &self.cells[*k];
                let (dx, dy) = (c.x as i64 - x, c.y as i64 - y);
                (dx * dx + dy * dy, *k)
            });
            if let Some(k) = donor {
                let seed = (0.05 * full_host).min(0.25 * self.cells[k].host_c);
                self.cells[k].host_c -= seed;
                self.cells[n].host_c += seed;
            }
        }
    }

    /// New tissue takes symbionts with it from the tissue that grows it: every cell from
    /// index `first_new` on that holds living host tissue and no symbionts and for which
    /// `takes` holds gets half the symbionts of the nearest cell of the colony that has some
    /// (the lower index among equals). Symbionts multiply only where there are some (`body`),
    /// so without this a new cell could never be colonised. Nothing is made: the symbionts
    /// move.
    pub fn seed_symbionts(&mut self, first_new: usize, takes: impl Fn(&CoralCell) -> bool) {
        for n in first_new..self.cells.len() {
            if self.cells[n].sym_c > 0.0 || self.cells[n].host_c <= 0.0 || !takes(&self.cells[n]) {
                continue;
            }
            let (x, y) = (self.cells[n].x as i64, self.cells[n].y as i64);
            let donor = (0..self.cells.len()).filter(|k| *k != n && self.cells[*k].sym_c > 0.0).min_by_key(|k| {
                let c = &self.cells[*k];
                let (dx, dy) = (c.x as i64 - x, c.y as i64 - y);
                (dx * dx + dy * dy, *k)
            });
            if let Some(k) = donor {
                let half = 0.5 * self.cells[k].sym_c;
                self.cells[k].sym_c -= half;
                self.cells[n].sym_c += half;
                // the symbionts keep the pigment they had acclimated to
                self.cells[n].pigment = self.cells[k].pigment;
            }
        }
    }

    /// The target full depth this colony reaches into its layer once its skeleton fills it:
    /// as deep as it is wide (its width in fine cells times `FINE_M`), at least the species'
    /// `depth_min_m`, at most the layer's depth.
    /// An anemone's colony is as deep as its adult crown is wide (`anemone::depth_m`), whatever
    /// its stage and however it stands, so that a cell holds the same tissue on a wall as on a
    /// top.
    pub fn full_depth(&self, cfg: &WorldConfig, sp: &SpeciesDef) -> f64 {
        if sp.plan == BodyPlan::Anemone {
            return anemone::depth_m(sp).min(cfg.layer_depth_m(self.layer));
        }
        let xs = || self.cells.iter().map(|c| c.x as usize);
        let width = match (xs().min(), xs().max()) {
            (Some(lo), Some(hi)) => (hi - lo + 1) as f64 * FINE_M,
            _ => 0.0,
        };
        width.max(sp.body.depth_min_m).min(cfg.layer_depth_m(self.layer))
    }

    /// Sets how deep the colony reaches into its layer (`full_depth`).
    pub fn set_depth(&mut self, cfg: &WorldConfig, sp: &SpeciesDef) {
        self.depth_m = self.full_depth(cfg, sp);
    }

    /// The tissue area of one patch of this colony, m²: a fine cell's edge times the
    /// colony's depth times the species' `area_factor`.
    pub fn patch_area_m2(&self, sp: &SpeciesDef) -> f64 {
        FINE_M * self.depth_m * sp.body.area_factor
    }

    /// Host and symbiont carbon of the whole colony, mol.
    pub fn tissue_c(&self) -> f64 {
        self.cells.iter().map(|c| c.host_c + c.sym_c).sum()
    }

    /// The skeleton that fills one of this colony's cells, mol CaCO3; 0 for a soft coral.
    pub fn skeleton_per_cell(&self, sp: &SpeciesDef) -> f64 {
        sp.stony.as_ref().map_or(0.0, |st| skeleton::cell_mol(self.depth_m, st))
    }

    /// The matter in the colony (as `Corals::elements` counts it).
    pub fn elements(&self) -> Elements {
        let mut e = biomass_elements().scaled(self.tissue_c());
        e.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(self.reserve_c));
        e.add(Elements { c: 1.0, o: 3.0, ca: 1.0, ..Elements::default() }.scaled(self.skeleton_mol));
        e
    }
}

/// Whether the taken fine cell (x, y) touches open water: one of its four neighbours is
/// open water. Only such cells carry tissue; they are the colony's patches.
pub fn touches_water(fine: &Fine, x: usize, y: usize) -> bool {
    [(0i64, -1i64), (-1, 0), (1, 0), (0, 1)].iter().any(|(dx, dy)| {
        let (nx, ny) = (x as i64 + dx, y as i64 + dy);
        fine.in_bounds(nx, ny) && fine.is_water(nx as usize, ny as usize)
    })
}

/// What `Corals::cut_stalk` took: the layer, the fine cells that are water again, all that
/// left the tank, and whether the colony went with its last stalk.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub layer: Layer,
    pub cells: Vec<(usize, usize)>,
    pub elements: Elements,
    pub colony_gone: bool,
}

/// A recruit that settled: its colony's id, its layer and the fine cells it took.
pub type Settled = (u32, Layer, Vec<(usize, usize)>);

/// How a frag refused by the tank's `coral.max_patches` is told (the cap follows in brackets).
pub const FULL_TANK: &str = "the tank holds as many coral patches as it may";

/// Every coral of a tank, and the species they are of.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    /// Pieces of soft coral that let go of their colony and are carried by the current until
    /// they attach, leave through the overflow or die (`drift`).
    pub adrift: Vec<drift::Piece>,
    /// What stands in each layer's water; the index is `Layer as usize`.
    pub occ: [Occupancy; 2],
    /// What all colonies fixed, burnt and ate since the tank day began, and over the whole
    /// day before.
    pub today: DayTotals,
    pub yesterday: DayTotals,
    /// Per-species daily totals (not serialized; save format unchanged).
    #[serde(skip)]
    pub today_by_species: Vec<CoralSpeciesDay>,
    #[serde(skip)]
    pub yesterday_by_species: Vec<CoralSpeciesDay>,
}

impl PartialEq for Corals {
    fn eq(&self, other: &Self) -> bool {
        self.species == other.species
            && self.colonies == other.colonies
            && self.next_id == other.next_id
            && self.adrift == other.adrift
            && self.occ == other.occ
            && self.today == other.today
            && self.yesterday == other.yesterday
    }
}

/// Carbon all colonies together fixed, burnt and ate (drifting microbes, particles and
/// dissolved organic carbon) in a tank day, mol C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DayTotals {
    pub fixed_c: f64,
    pub burnt_c: f64,
    pub eaten_c: f64,
}

/// Per-species coral daily totals (in-memory; logged once per tank day in `species_day`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CoralSpeciesDay {
    pub fixed_c: f64,
    pub burnt_c: f64,
    pub eaten_c: f64,
    pub spawned: u32,
    pub split: u32,
    pub died: u32,
}

impl Corals {
    /// Gives each species the program's scent for its name: a tank's file does not hold it.
    pub fn refresh_scents(&mut self) {
        for sp in &mut self.species {
            sp.scent = species::built_in_scent(&sp.name);
        }
    }

    /// Mutable entry for species `species` in `today_by_species`.
    pub fn species_today_mut(&mut self, species: u16) -> &mut CoralSpeciesDay {
        let i = usize::from(species);
        if self.today_by_species.len() <= i {
            self.today_by_species.resize(i + 1, CoralSpeciesDay::default());
        }
        &mut self.today_by_species[i]
    }

    /// Yesterday's daily totals for coral species `species`.
    pub fn species_yesterday(&self, species: usize) -> CoralSpeciesDay {
        self.yesterday_by_species.get(species).copied().unwrap_or_default()
    }

    /// The built-in species and no colony, for a tank of this size.
    pub fn new(cfg: &WorldConfig) -> Corals {
        let (w, h) = (cfg.length_cells * FINE, HEIGHT_FINE);
        Corals {
            species: species::built_in(),
            colonies: Vec::new(),
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(w, h), Occupancy::new(w, h)],
            today: DayTotals::default(),
            yesterday: DayTotals::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    /// The layer `layer` as corals see it.
    pub fn fine<'a>(&'a self, layer: Layer, grid: &'a Grid) -> Fine<'a> {
        Fine { grid, occ: &self.occ[layer as usize] }
    }

    /// The matter in all colonies: tissue (host and symbionts) as biomass, the reserve as
    /// carbohydrate (CH2O), the skeleton as CaCO3. A dead colony's skeleton still counts.
    pub fn elements(&self) -> Elements {
        let mut e = Elements::default();
        for c in &self.colonies {
            e.add(c.elements());
        }
        for piece in &self.adrift {
            e.add(piece.elements());
        }
        e
    }

    /// Whether the colony is the tissue half of an anemone's polyp (`BodyPlan::Anemone`).
    pub fn is_anemone(&self, colony: &Colony) -> bool {
        self.species.get(colony.species as usize).is_some_and(|sp| sp.plan == BodyPlan::Anemone)
    }

    /// How many patches (cells that carry tissue) all living colonies have. An anemone's cells
    /// are not counted: `coral.max_patches` limits corals, not polyps (design, section 1).
    pub fn n_patches(&self) -> usize {
        self.colonies.iter().filter(|c| c.alive && !self.is_anemone(c)).map(|c| c.cells.iter().filter(|x| x.host_c > 0.0).count()).sum()
    }

    /// The fine cells a frag of species `sp` takes when it is set at (x, y) of a layer, with
    /// its tips and stalks, or why it cannot stand there. A stony frag is a disc of
    /// `branch_radius_cells` around (x, y) with one tip pointing up; a soft frag is one stalk
    /// `stalk_width_cells` wide and 4 rows high whose left foot is (x, y). Every cell must be
    /// open water, and the frag must stand. In the rock layer (`behind` is `None`) it stands
    /// on rock: a stony frag must touch some, a stalk must have some directly under its foot.
    /// In the front layer (`behind` is the rock layer's grid) it stands likewise on the bed or
    /// on front rock, or in front of rock: a cell of it has rock behind it.
    #[allow(clippy::type_complexity)]
    pub fn frag_shape(
        fine: &Fine,
        behind: Option<&Grid>,
        sp: &SpeciesDef,
        x: usize,
        y: usize,
    ) -> Result<(Vec<(usize, usize)>, Vec<Tip>, Vec<Stalk>), String> {
        let (x, y) = (x as i64, y as i64);
        let solid = |cx: i64, cy: i64| {
            fine.in_bounds(cx, cy)
                && (fine.is_rock(cx as usize, cy as usize)
                    || (behind.is_some() && fine.is_sand(cx as usize, cy as usize)))
        };
        let mut cells = Vec::new();
        let (tips, stalks, footed) = match (&sp.stony, &sp.soft) {
            (Some(st), _) => {
                let r = st.branch_radius_cells;
                let reach = r.ceil() as i64;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        if (dx * dx + dy * dy) as f64 <= r * r {
                            cells.push((x + dx, y + dy));
                        }
                    }
                }
                let footed = cells
                    .iter()
                    .any(|(cx, cy)| [(0, 1), (-1, 0), (1, 0), (0, -1)].iter().any(|(dx, dy)| solid(cx + dx, cy + dy)));
                let tip = Tip { x: x as f32, y: y as f32, angle: 0.0, since_fork: 0.0, live: true };
                (vec![tip], Vec::new(), footed)
            }
            (None, Some(so)) => {
                let (width, height) = (so.stalk_width_cells.round() as i64, 4);
                for dy in 0..height {
                    for dx in 0..width {
                        cells.push((x + dx, y - dy));
                    }
                }
                let footed = (0..width).any(|dx| solid(x + dx, y + 1));
                let stalk = Stalk::upright(x.max(0) as u16, y.max(0) as u16, height as u16, width as usize);
                (Vec::new(), vec![stalk], footed)
            }
            (None, None) => return Err(format!("{} has no body plan to build a frag from", sp.name)),
        };
        if let Some((cx, cy)) =
            cells.iter().find(|(cx, cy)| !fine.in_bounds(*cx, *cy) || !fine.is_water(*cx as usize, *cy as usize))
        {
            return Err(format!("the frag does not fit: fine cell ({cx}, {cy}) is not open water"));
        }
        let before_rock = behind.is_some_and(|rock| {
            cells.iter().any(|(cx, cy)| rock.kind(*cx as usize / FINE, *cy as usize / FINE) == CellKind::Rock)
        });
        if !footed && !before_rock {
            return Err(match behind {
                None => "a frag in the rock layer needs rock to stand on".into(),
                Some(_) => "a frag in the front layer needs the bed or rock to stand on, or rock behind it".into(),
            });
        }
        Ok((cells.into_iter().map(|(cx, cy)| (cx as usize, cy as usize)).collect(), tips, stalks))
    }

    /// Whether a frag of species `species` may be set at fine cell (x, y) of `layer`: it fits
    /// and stands (`frag_shape`), none of its cells lies in the surface row or within 2 cells
    /// of another colony (living or dead), and the tank stays within `coral.max_patches`.
    pub fn can_place(
        &self,
        grids: [&Grid; 2],
        species: usize,
        layer: Layer,
        x: usize,
        y: usize,
        p: &Params,
    ) -> Result<(), String> {
        self.can_place_beside(grids, species, layer, x, y, p, self.n_patches(), frag::Frag::Small)
    }

    /// `can_place` for the 5 cm frag a keeper sets (`frag::shop_frag`).
    pub fn can_place_shop(
        &self,
        grids: [&Grid; 2],
        species: usize,
        layer: Layer,
        x: usize,
        y: usize,
        p: &Params,
    ) -> Result<(), String> {
        self.can_place_beside(grids, species, layer, x, y, p, self.n_patches(), frag::Frag::Shop)
    }

    /// The cells, tips and stalks of a frag of `sp` at (x, y) of the layer `fine`: the small
    /// one (`frag_shape`) or the shop's (`frag::shop_frag`).
    pub fn shape_of(
        fine: &Fine,
        behind: Option<&Grid>,
        sp: &SpeciesDef,
        x: usize,
        y: usize,
        frag: frag::Frag,
    ) -> Result<frag::FragShape, String> {
        match frag {
            frag::Frag::Small => Corals::frag_shape(fine, behind, sp, x, y)
                .map(|(cells, tips, stalks)| frag::FragShape { cells, tips, stalks }),
            frag::Frag::Shop => frag::shop_frag(fine, behind, sp, x, y),
        }
    }

    /// `can_place` with the tank's patches counted beforehand (`n_patches`), for a caller
    /// that asks of many places, and for either frag.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn can_place_beside(
        &self,
        grids: [&Grid; 2],
        species: usize,
        layer: Layer,
        x: usize,
        y: usize,
        p: &Params,
        n_patches: usize,
        frag: frag::Frag,
    ) -> Result<(), String> {
        self.placeable_shape(grids, species, layer, x, y, p, n_patches, frag).map(|_| ())
    }

    /// `can_place_beside`, giving the frag's shape where it may be set.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn placeable_shape(
        &self,
        grids: [&Grid; 2],
        species: usize,
        layer: Layer,
        x: usize,
        y: usize,
        p: &Params,
        n_patches: usize,
        frag: frag::Frag,
    ) -> Result<frag::FragShape, String> {
        let Some(sp) = self.species.get(species) else {
            return Err(format!("there is no coral species {species}"));
        };
        if sp.plan == BodyPlan::Anemone {
            return Err(format!("{} is not set as a frag: its polyps come in on live rock", sp.name));
        }
        let fine = self.fine(layer, grids[layer as usize]);
        let behind = (layer == Layer::Front).then_some(grids[Layer::Rock as usize]);
        if !fine.in_bounds(x as i64, y as i64) {
            return Err(format!("fine cell ({x}, {y}) lies outside the tank"));
        }
        let shape = Corals::shape_of(&fine, behind, sp, x, y, frag)?;
        let cells = &shape.cells;
        if cells.iter().any(|(_, cy)| *cy == 0) {
            return Err("a frag may not reach the surface row".into());
        }
        let occ = &self.occ[layer as usize];
        for (cx, cy) in cells {
            for ny in cy.saturating_sub(2)..=(cy + 2).min(occ.h - 1) {
                for nx in cx.saturating_sub(2)..=(cx + 2).min(occ.w - 1) {
                    if occ.get(nx, ny) != FREE {
                        return Err(format!("another colony stands within 2 cells, at ({nx}, {ny})"));
                    }
                }
            }
        }
        // its patches: every cell of a stalk; of a stony frag the cells that touch water
        let own: std::collections::HashSet<(usize, usize)> = cells.iter().copied().collect();
        let patches = if sp.soft.is_some() {
            cells.len()
        } else {
            cells
                .iter()
                .filter(|(cx, cy)| {
                    [(0i64, -1i64), (-1, 0), (1, 0), (0, 1)].iter().any(|(dx, dy)| {
                        let (nx, ny) = (*cx as i64 + dx, *cy as i64 + dy);
                        fine.in_bounds(nx, ny)
                            && fine.is_water(nx as usize, ny as usize)
                            && !own.contains(&(nx as usize, ny as usize))
                    })
                })
                .count()
        };
        if n_patches + patches > p.coral.max_patches {
            return Err(format!("{FULL_TANK} ({})", p.coral.max_patches));
        }
        Ok(shape)
    }

    /// Takes colony `id` out of the tank, living or dead: its cells are water again. Returns
    /// its layer, the fine cells it held, and all it was made of (tissue, reserve, skeleton).
    #[allow(clippy::type_complexity)]
    pub fn remove(&mut self, grids: [&Grid; 2], id: u32) -> Option<(Layer, Vec<(usize, usize)>, Elements)> {
        let i = self.colonies.iter().position(|c| c.id == id)?;
        let colony = self.colonies.remove(i);
        let cells: Vec<(usize, usize)> = colony.cells.iter().map(|c| (c.x as usize, c.y as usize)).collect();
        for (x, y) in &cells {
            self.occ[colony.layer as usize].set(grids[colony.layer as usize], *x, *y, FREE);
        }
        Some((colony.layer, cells, colony.elements()))
    }

    /// Cuts stalk `stalk` off the soft colony `id`: its cells that no other stalk holds are
    /// water again, and their tissue, with the same share of the colony's reserve, is what
    /// `Cut::elements` says left. Cutting the last stalk takes the whole colony, as `remove`
    /// does. Refused, with nothing changed, for an unknown colony or stalk and for a colony
    /// without stalks.
    pub fn cut_stalk(&mut self, grids: [&Grid; 2], cfg: &WorldConfig, id: u32, stalk: usize) -> Result<Cut, String> {
        let Some(i) = self.colonies.iter().position(|c| c.id == id) else {
            return Err(format!("there is no colony {id}"));
        };
        let c = &self.colonies[i];
        if c.stalks.is_empty() {
            return Err(format!("colony {id} has no stalks to cut"));
        }
        if stalk >= c.stalks.len() {
            return Err(format!("colony {id} has no stalk {stalk}"));
        }
        if c.stalks.len() == 1 {
            let (layer, cells, elements) = self.remove(grids, id).expect("the colony is there");
            return Ok(Cut { layer, cells, elements, colony_gone: true });
        }
        let sp = self.species[c.species as usize].clone();
        let so = sp.soft.as_ref().ok_or_else(|| format!("colony {id} has no stalks to cut"))?;
        let its = soft::stalk_cells(&c.stalks[stalk], so);
        let others: std::collections::HashSet<(usize, usize)> = c
            .stalks
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != stalk)
            .flat_map(|(_, s)| soft::stalk_cells(s, so))
            .collect();
        let layer = c.layer;
        let tissue = c.tissue_c();
        let c = &mut self.colonies[i];
        let (gone, stay): (Vec<CoralCell>, Vec<CoralCell>) = c.cells.iter().cloned().partition(|k| {
            let at = (k.x as usize, k.y as usize);
            its.contains(&at) && !others.contains(&at)
        });
        let cut_c: f64 = gone.iter().map(|k| k.host_c + k.sym_c).sum();
        // the reserve goes with the tissue; a stalk without tissue takes its share by cells
        let share = if tissue > 0.0 { cut_c / tissue } else { gone.len() as f64 / c.cells.len() as f64 };
        let reserve = c.reserve_c * share;
        c.reserve_c -= reserve;
        c.cells = stay;
        c.stalks.remove(stalk);
        c.set_depth(cfg, &sp);
        let cells: Vec<(usize, usize)> = gone.iter().map(|k| (k.x as usize, k.y as usize)).collect();
        for (x, y) in &cells {
            self.occ[layer as usize].set(grids[layer as usize], *x, *y, FREE);
        }
        let mut elements = biomass_elements().scaled(cut_c);
        elements.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(reserve));
        Ok(Cut { layer, cells, elements, colony_gone: false })
    }

    /// Sets a frag of species `species` in colour form `form` at the fine cell (x, y) of
    /// `layer` (`frag_shape` says which cells it takes). Its patches carry the species'
    /// tissue (`host_c_m2`, `sym_c_m2`), it has a reserve of `reserve_start` per tissue
    /// carbon and, if stony, the skeleton that fills its cells. All of it is booked as
    /// imported. Returns the new colony's id and the cells it took; the caller tells the
    /// world (`World::shape_changed`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_frag(
        &mut self,
        cfg: &WorldConfig,
        grids: [&Grid; 2],
        ledger: &mut Ledger,
        species: usize,
        form: usize,
        net: Net,
        layer: Layer,
        x: usize,
        y: usize,
        step: u64,
        p: &Params,
    ) -> Result<(u32, Vec<(usize, usize)>), String> {
        self.add_frag_of(cfg, grids, ledger, species, form, net, layer, x, y, step, p, frag::Frag::Small)
    }

    /// `add_frag` for either frag: the small one, or the 5 cm one a keeper sets
    /// (`frag::shop_frag`), filled in the same way, cell by cell.
    #[allow(clippy::too_many_arguments)]
    pub fn add_frag_of(
        &mut self,
        cfg: &WorldConfig,
        grids: [&Grid; 2],
        ledger: &mut Ledger,
        species: usize,
        form: usize,
        net: Net,
        layer: Layer,
        x: usize,
        y: usize,
        step: u64,
        p: &Params,
        frag: frag::Frag,
    ) -> Result<(u32, Vec<(usize, usize)>), String> {
        let grid = grids[layer as usize];
        let behind = (layer == Layer::Front).then_some(grids[Layer::Rock as usize]);
        let max_patches = p.coral.max_patches;
        let Some(sp) = self.species.get(species).cloned() else {
            return Err(format!("there is no coral species {species}"));
        };
        if form >= sp.forms.len() {
            return Err(format!("{} has no colour form {form}", sp.name));
        }
        self.can_place_beside(grids, species, layer, x, y, p, self.n_patches(), frag)?;
        let frag::FragShape { cells: taken, tips, stalks } =
            Corals::shape_of(&self.fine(layer, grid), behind, &sp, x, y, frag)?;
        let kind = if sp.plan.is_stony() { CORAL } else { SOFT };
        for (cx, cy) in &taken {
            self.occ[layer as usize].set(grid, *cx, *cy, kind);
        }
        let mut colony = Colony {
            id: self.next_id,
            species: species as u16,
            form: form as u8,
            parent: None,
            born_step: step,
            layer,
            behaviour: CoralBehaviour::Network(net),
            cells: taken
                .iter()
                .map(|(cx, cy)| CoralCell {
                    x: *cx as u16,
                    y: *cy as u16,
                    host_c: 0.0,
                    sym_c: 0.0,
                    ext: 0.0,
                    touch: 0.0,
                    stress: 0.0,
                    light_mean: 0.0,
                    pulse: 0.0,
                    pigment: 1.0,
                })
                .collect(),
            tips,
            stalks,
            depth_m: 0.0,
            reserve_c: 0.0,
            skeleton_mol: 0.0,
            alive: true,
            last_spawn_step: 0,
        };
        colony.set_depth(cfg, &sp);
        let area = colony.patch_area_m2(&sp);
        let fine = self.fine(layer, grid);
        let mut patches = 0;
        for cell in &mut colony.cells {
            let wet = touches_water(&fine, cell.x as usize, cell.y as usize);
            // a stony coral's tissue lies on its surface; a soft coral's stalk is tissue throughout
            match &sp.soft {
                Some(so) => cell.host_c = soft::cell_c(colony.depth_m, so),
                None if wet => cell.host_c = sp.body.host_c_m2 * area,
                None => {}
            }
            if wet {
                patches += 1;
            }
        }
        // symbionts on all tissue that meets the water, a soft coral's polyps included
        let crowns = sp.soft.as_ref().map(|so| soft::crown_areas(&colony, so));
        for (k, cell) in colony.cells.iter_mut().enumerate() {
            if touches_water(&fine, cell.x as usize, cell.y as usize) {
                cell.sym_c = sp.body.sym_c_m2 * (area + crowns.as_ref().map_or(0.0, |c| c[k]));
            }
        }
        if self.n_patches() + patches > max_patches {
            for (cx, cy) in &taken {
                self.occ[layer as usize].set(grid, *cx, *cy, FREE);
            }
            return Err(format!("{FULL_TANK} ({max_patches})"));
        }
        colony.reserve_c = sp.body.reserve_start * colony.tissue_c();
        colony.skeleton_mol = colony.skeleton_per_cell(&sp) * colony.cells.len() as f64;
        ledger.imported.add(colony.elements());
        self.next_id += 1;
        let id = colony.id;
        self.colonies.push(colony);
        Ok((id, taken))
    }

    /// Checks the records against the layers (`grids[Layer as usize]`): every colony cell is
    /// marked in its layer as its body plan says (`CORAL` or `SOFT`; `DEAD` in a dead stony
    /// colony); every marked fine cell belongs to exactly one colony; none lies in rock or
    /// sand; species and forms exist; every amount is finite and not negative. Names the
    /// first fault.
    pub fn check(&self, grids: [&Grid; 2]) -> Result<(), String> {
        for def in &self.species {
            def.validate().map_err(|e| format!("coral species {}: {e}", def.name))?;
        }
        for (l, (occ, grid)) in self.occ.iter().zip(grids).enumerate() {
            if (occ.w, occ.h) != (grid.w * FINE, grid.h * FINE) || occ.kind.len() != occ.w * occ.h {
                return Err(format!("the coral cells of layer {l} do not fit its grid"));
            }
            for (i, kind) in occ.kind.iter().enumerate() {
                let (x, y) = (i % occ.w, i / occ.w);
                if ![FREE, CORAL, SOFT, DEAD].contains(kind) {
                    return Err(format!("fine cell ({x}, {y}) of layer {l} holds the unknown kind {kind}"));
                }
                if *kind != FREE && grid.kind(x / FINE, y / FINE) != CellKind::Water {
                    return Err(format!("a coral cell lies inside rock or sand at ({x}, {y}) of layer {l}"));
                }
            }
        }
        for piece in &self.adrift {
            piece.check(self).map_err(|e| format!("the piece adrift {}: {e}", piece.id))?;
        }
        // how many colonies claim each fine cell
        let mut claims: [Vec<u8>; 2] = [vec![0; self.occ[0].kind.len()], vec![0; self.occ[1].kind.len()]];
        let mut ids = std::collections::HashSet::new();
        for c in &self.colonies {
            let id = c.id;
            if !ids.insert(id) || id >= self.next_id || self.adrift.iter().any(|p| p.id == id) {
                return Err(format!("colony {id} has an id that is taken or was never given"));
            }
            let Some(def) = self.species.get(c.species as usize) else {
                return Err(format!("colony {id} is of species {} which does not exist", c.species));
            };
            if c.form as usize >= def.forms.len() {
                return Err(format!("colony {id} has colour form {} which {} does not have", c.form, def.name));
            }
            // an anemone's colony runs on its polyp's outputs, and only an anemone's does
            if (def.plan == BodyPlan::Anemone) != matches!(c.behaviour, CoralBehaviour::Polyp(_)) {
                return Err(format!(
                    "colony {id} of {}: only an anemone's colony runs on its polyp's outputs, and it always does",
                    def.name
                ));
            }
            let layer = grids[(c.layer as usize).min(1)];
            if let Some(k) = c.stalks.iter().position(|st| {
                st.steps.is_empty()
                    || st.steps.iter().any(|s| s.x as usize >= layer.w * FINE || s.y as usize >= layer.h * FINE)
            }) {
                return Err(format!("colony {id}: its stalk {k} has no step, or a step outside the tank"));
            }
            let amounts = [("depth", c.depth_m), ("reserve", c.reserve_c), ("skeleton", c.skeleton_mol)];
            if let Some((what, v)) = amounts.iter().find(|(_, v)| !v.is_finite() || *v < 0.0) {
                return Err(format!("colony {id}: its {what} is {v}"));
            }
            let want = match (def.plan, c.alive) {
                (BodyPlan::StonyBranching | BodyPlan::StonyPlating, true) => CORAL,
                (BodyPlan::StonyBranching | BodyPlan::StonyPlating, false) => DEAD,
                (BodyPlan::SoftStalked | BodyPlan::Anemone, _) => SOFT,
            };
            let occ = &self.occ[c.layer as usize];
            for cell in &c.cells {
                let (x, y) = (cell.x as usize, cell.y as usize);
                if x >= occ.w || y >= occ.h {
                    return Err(format!("colony {id} has a cell outside the tank at ({x}, {y})"));
                }
                if occ.get(x, y) != want {
                    return Err(format!(
                        "colony {id}'s cell ({x}, {y}) is marked {} in its layer, not {want}",
                        occ.get(x, y)
                    ));
                }
                let claim = &mut claims[c.layer as usize][y * occ.w + x];
                if *claim > 0 {
                    return Err(format!("the coral cell ({x}, {y}) is claimed twice (colony {id})"));
                }
                *claim = 1;
                let tissue = [cell.host_c, cell.sym_c];
                let state = [cell.ext, cell.touch, cell.stress, cell.light_mean, cell.pulse];
                if tissue.iter().any(|v| !v.is_finite() || *v < 0.0) || state.iter().any(|v| !v.is_finite()) {
                    return Err(format!("colony {id}'s cell ({x}, {y}) holds an amount that is not a quantity"));
                }
            }
            if c.tips.iter().any(|t| ![t.x, t.y, t.angle, t.since_fork].iter().all(|v| v.is_finite())) {
                return Err(format!("colony {id} has a tip that is not finite"));
            }
            if !c.behaviour.is_valid(&def.dials) {
                return Err(format!("colony {id}'s controller has a value that is not finite or in range"));
            }
        }
        for (l, occ) in self.occ.iter().enumerate() {
            if let Some(i) = (0..occ.kind.len()).find(|i| occ.kind[*i] != FREE && claims[l][*i] == 0) {
                return Err(format!("the coral cell ({}, {}) of layer {l} belongs to no colony", i % occ.w, i / occ.w));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;

    /// A colony of species 0 (stony) with no cells and no matter, for tests to fill.
    pub(crate) fn bare_colony(corals: &mut Corals, layer: Layer) -> Colony {
        let id = corals.next_id;
        corals.next_id += 1;
        Colony {
            id,
            species: 0,
            form: 0,
            parent: None,
            born_step: 0,
            layer,
            behaviour: CoralBehaviour::Network(Net::flat([0.0; crate::net::N_OUT])),
            cells: Vec::new(),
            tips: Vec::new(),
            stalks: Vec::new(),
            depth_m: 0.03,
            reserve_c: 0.0,
            skeleton_mol: 0.0,
            alive: true,
            last_spawn_step: 0,
        }
    }

    /// A cell at (x, y) with the given tissue and everything else at rest.
    pub(crate) fn cell(x: usize, y: usize, host_c: f64, sym_c: f64) -> CoralCell {
        CoralCell {
            x: x as u16,
            y: y as u16,
            host_c,
            sym_c,
            ext: 0.0,
            touch: 0.0,
            stress: 0.0,
            light_mean: 0.0,
            pulse: 0.0,
            pigment: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::{bare_colony, cell};
    use super::*;
    use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
    use crate::testutil::small_world;

    /// The small test world's two grids and an empty set of corals, with a free water cell of
    /// the slice (in fine cells) that has rock or sand somewhere in the tank to test against.
    fn stage() -> (Grid, Grid, Corals) {
        let w = small_world(3);
        (w.grid.clone(), w.front.clone(), Corals::new(&w.cfg))
    }

    /// The first fine cell of the first environment cell of `kind`.
    fn first(grid: &Grid, kind: CellKind) -> (usize, usize) {
        let i = (0..grid.w * grid.h).find(|i| grid.kind(i % grid.w, i / grid.w) == kind).unwrap();
        (i % grid.w * FINE, i / grid.w * FINE)
    }

    #[test]
    fn no_colonies_hold_no_matter() {
        let (grid, front, corals) = stage();
        assert_eq!(corals.elements(), Elements::default());
        assert!(corals.colonies.is_empty());
        assert!(corals.occ.iter().all(Occupancy::is_empty));
        assert_eq!((corals.occ[0].w, corals.occ[0].h), (grid.w * FINE, HEIGHT_FINE));
        corals.check([&grid, &front]).unwrap();
    }

    #[test]
    fn tissue_reserve_and_skeleton_are_counted_as_what_they_are() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let mut c = bare_colony(&mut corals, Layer::Rock);
        c.cells.push(cell(x, y, 2.0, 0.5));
        c.reserve_c = 3.0;
        c.skeleton_mol = 7.0;
        corals.occ[0].set(&grid, x, y, CORAL);
        corals.colonies.push(c);
        corals.check([&grid, &front]).unwrap();
        let e = corals.elements();
        assert!((e.c - (2.5 + 3.0 + 7.0)).abs() < 1e-12);
        assert!((e.n - 2.5 * BIOMASS_N_PER_C).abs() < 1e-12);
        assert!((e.p - 2.5 * BIOMASS_P_PER_C).abs() < 1e-12);
        assert!((e.ca - 7.0).abs() < 1e-12);
        assert!((e.o - (2.5 * (1.0 + 4.0 * BIOMASS_P_PER_C) + 3.0 + 21.0)).abs() < 1e-12);
        assert_eq!(e.si, 0.0);
    }

    #[test]
    fn the_screen_conserves_photons() {
        let poc = &species::built_in()[0];
        let light: [f32; N_BANDS] = std::array::from_fn(|b| 10.0 + b as f32);
        // (the brown form has no pigment: the last check below)
        for form in poc.forms.iter().filter(|f| !f.pigments.is_empty()) {
            let (passed, absorbed) = screen(&light, &form.pigments, poc.body.host_c_m2);
            for b in 0..N_BANDS {
                assert!((passed[b] + absorbed[b] - light[b]).abs() < 1e-6, "{}: band {b}", form.name);
                assert!(passed[b] >= 0.0 && absorbed[b] >= 0.0);
            }
            // the largest share is taken in the band of the pigment's peak
            let share = |b: usize| absorbed[b] / light[b];
            let most = (0..N_BANDS).max_by(|a, b| share(*a).total_cmp(&share(*b))).unwrap();
            let peak_band = ((form.pigments[0].absorb_nm - 380.0) / 20.0) as usize;
            assert_eq!(most, peak_band, "{}", form.name);
            // far from the peak nearly everything passes
            assert!(share(15) < 1e-3, "{}: {}", form.name, share(15));
        }
        // the green form's one pigment takes 86% in its band (1 - exp(-1.935))
        let (_, absorbed) = screen(&light, &poc.forms[1].pigments, poc.body.host_c_m2);
        let b = 5; // 480 to 500 nm
        assert!((absorbed[b] / light[b] - 0.856).abs() < 0.002, "{}", absorbed[b] / light[b]);
        // no pigment, no screen
        let (passed, absorbed) = screen(&light, &[], 1.5);
        assert_eq!((passed, absorbed), (light, [0.0; N_BANDS]));
    }

    #[test]
    fn emission_shares_sum_to_one_or_zero() {
        let poc = &species::built_in()[0];
        for pg in poc.forms.iter().flat_map(|f| &f.pigments) {
            let (absorb, emit) = pigment_bands(pg);
            let total: f32 = emit.iter().sum();
            if pg.quantum_yield > 0.0 {
                assert!((total - 1.0).abs() < 1e-5, "{total}");
                let most = (0..N_BANDS).max_by(|a, b| emit[*a].total_cmp(&emit[*b])).unwrap();
                assert_eq!(most, ((pg.emit_nm - 380.0) / 20.0) as usize);
            } else {
                assert_eq!(total, 0.0);
            }
            let top = absorb.iter().cloned().fold(0.0, f32::max);
            assert!((top as f64 - pg.peak_m2_per_mol_c).abs() < 1e-6);
        }
    }

    #[test]
    fn a_coral_cell_changes_no_slot() {
        let (grid, _, mut corals) = stage();
        let before = grid.clone();
        let (x, y) = first(&grid, CellKind::Water);
        corals.occ[0].set(&grid, x, y, CORAL);
        corals.occ[0].set(&grid, x + 1, y, SOFT);
        assert_eq!(grid, before, "the environment grid is untouched");
        assert_eq!(grid.slot(x / FINE, y / FINE), None, "water holds no slot, with or without coral");
        assert_eq!((grid.n_slots(), grid.n_porous()), (before.n_slots(), before.n_porous()));
        assert_eq!((corals.occ[0].get(x, y), corals.occ[0].get(x + 1, y)), (CORAL, SOFT));
        // the layer as corals see it: the two cells are no longer water, and block light
        let fine = corals.fine(Layer::Rock, &grid);
        assert!(!fine.is_water(x, y) && fine.solid(x, y));
        assert!(fine.is_water(x, y + 1) && !fine.solid(x, y + 1));
        let (rx, ry) = first(&grid, CellKind::Rock);
        assert!(fine.is_rock(rx, ry) && !fine.is_sand(rx, ry) && !fine.is_water(rx, ry) && fine.solid(rx, ry));
        let (sx, sy) = first(&grid, CellKind::Sand);
        assert!(fine.is_sand(sx, sy) && fine.solid(sx, sy));
        assert!(fine.in_bounds(0, 0) && fine.in_bounds(fine.w() as i64 - 1, fine.h() as i64 - 1));
        assert!(!fine.in_bounds(-1, 0) && !fine.in_bounds(0, fine.h() as i64) && !fine.in_bounds(fine.w() as i64, 0));
    }

    #[test]
    #[should_panic(expected = "coral stands in water only")]
    fn coral_in_rock_is_refused() {
        let (grid, _, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Rock);
        corals.occ[0].set(&grid, x, y, CORAL);
    }

    #[test]
    fn two_fine_cells_fill_an_environment_cell() {
        let (grid, _, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let (ex, ey) = (x / FINE, y / FINE);
        let occ = &mut corals.occ[0];
        assert!(!occ.filled(ex, ey));
        occ.set(&grid, x, y, CORAL);
        assert!(!occ.filled(ex, ey), "one of four is not enough");
        occ.set(&grid, x + 1, y + 1, DEAD);
        assert!(occ.filled(ex, ey));
        occ.set(&grid, x, y, FREE);
        assert!(!occ.filled(ex, ey));
    }

    #[test]
    fn check_names_a_coral_cell_without_a_colony() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&front, CellKind::Water);
        corals.occ[1].set(&front, x, y, CORAL);
        let err = corals.check([&grid, &front]).unwrap_err();
        assert_eq!(err, format!("the coral cell ({x}, {y}) of layer 1 belongs to no colony"));
    }

    #[test]
    fn check_names_a_cell_claimed_twice() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        corals.occ[0].set(&grid, x, y, CORAL);
        for _ in 0..2 {
            let mut c = bare_colony(&mut corals, Layer::Rock);
            c.cells.push(cell(x, y, 1.0, 0.1));
            corals.colonies.push(c);
        }
        let err = corals.check([&grid, &front]).unwrap_err();
        assert!(err.contains("is claimed twice"), "{err}");
    }

    #[test]
    fn check_names_a_coral_cell_inside_rock() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Rock);
        corals.occ[0].kind[y * corals.occ[0].w + x] = CORAL; // past `set`, as a damaged file would
        let err = corals.check([&grid, &front]).unwrap_err();
        assert_eq!(err, format!("a coral cell lies inside rock or sand at ({x}, {y}) of layer 0"));
    }

    #[test]
    fn check_names_wrong_marks_indices_and_amounts() {
        let (grid, front, corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let broken = |edit: &dyn Fn(&mut Corals)| {
            let mut c = corals.clone();
            let mut colony = bare_colony(&mut c, Layer::Rock);
            colony.cells.push(cell(x, y, 1.0, 0.1));
            c.occ[0].set(&grid, x, y, CORAL);
            c.colonies.push(colony);
            c.check([&grid, &front]).unwrap();
            edit(&mut c);
            c.check([&grid, &front]).unwrap_err()
        };
        assert!(broken(&|c| c.colonies[0].alive = false).contains("is marked 3 in its layer, not 5"));
        assert!(broken(&|c| c.colonies[0].species = 1).contains("is marked 3 in its layer, not 4"));
        assert!(broken(&|c| c.colonies[0].species = 9).contains("species 9 which does not exist"));
        assert!(broken(&|c| c.colonies[0].form = 7).contains("colour form 7"));
        assert!(broken(&|c| c.colonies[0].reserve_c = -1.0).contains("its reserve is -1"));
        assert!(broken(&|c| c.colonies[0].skeleton_mol = f64::NAN).contains("its skeleton is NaN"));
        assert!(broken(&|c| c.colonies[0].cells[0].host_c = f64::INFINITY).contains("not a quantity"));
        assert!(broken(&|c| c.colonies[0].cells[0].ext = f32::NAN).contains("not a quantity"));
        assert!(broken(&|c| {
            let CoralBehaviour::Network(net) = &mut c.colonies[0].behaviour else { panic!("expected network") };
            net.b1[0] = f32::NAN;
        }).contains("controller"));
        assert!(broken(&|c| c.colonies[0].cells[0].y = 60_000).contains("outside the tank"));
        assert!(broken(&|c| c.colonies[0].layer = Layer::Front).contains("is marked 0 in its layer"));
        assert!(broken(&|c| c.next_id = 1).contains("never given"));
        assert!(broken(&|c| c.occ[1] = Occupancy::new(4, 4)).contains("do not fit"));
        assert!(broken(&|c| c.occ[0].kind[0] = 9).contains("unknown kind 9"));
        assert!(broken(&|c| c.species[0].body.assim = 2.0).contains("body.assim"));
    }

    /// The small world with a living anemone colony of 3 cells, standing on rock of the rock
    /// layer, and its index among the species.
    fn with_a_polyp() -> (crate::world::World, usize) {
        let mut w = crate::testutil::small_world(3);
        let species = w.corals.species.iter().position(|d| d.plan == BodyPlan::Anemone).unwrap();
        // a fine cell on top of rock with three free cells above
        let fine = w.corals.fine(Layer::Rock, &w.grid);
        let (x, y) = (FINE..fine.occ.w - FINE)
            .flat_map(|x| (4..fine.occ.h - 1).map(move |y| (x, y)))
            .find(|&(x, y)| fine.is_rock(x, y + 1) && (0..6).all(|k| fine.is_water(x, y - k)))
            .unwrap();
        let mut c = bare_colony(&mut w.corals, Layer::Rock);
        c.species = species as u16;
        c.behaviour = CoralBehaviour::Polyp([0.0; crate::net::N_OUT]);
        c.cells = (0..3).map(|k| cell(x, y - k, 1e-5, 2e-6)).collect();
        for k in &c.cells {
            w.corals.occ[0].set(&w.grid, k.x as usize, k.y as usize, SOFT);
        }
        w.corals.colonies.push(c);
        w.corals.check([&w.grid, &w.front]).unwrap();
        (w, species)
    }

    #[test]
    fn anemone_cells_do_not_count_against_the_patch_limit() {
        let (mut w, _) = with_a_polyp();
        assert!(w.corals.is_anemone(&w.corals.colonies[0]));
        assert_eq!(w.corals.n_patches(), 0);
        // a coral beside it counts; the polyp still does not
        let mut c = bare_colony(&mut w.corals, Layer::Rock);
        let (x, y) = first(&w.grid, CellKind::Water);
        c.cells.push(cell(x, y, 1.0, 0.1));
        w.corals.occ[0].set(&w.grid, x, y, CORAL);
        w.corals.colonies.push(c);
        assert!(!w.corals.is_anemone(&w.corals.colonies[1]));
        assert_eq!(w.corals.n_patches(), 1);
    }

    #[test]
    fn the_shop_cannot_place_an_anemone() {
        let w = crate::testutil::small_world(3);
        let species = w.corals.species.iter().position(|d| d.plan == BodyPlan::Anemone).unwrap();
        let mut corals = w.corals.clone();
        let mut ledger = Ledger::default();
        let p = Params::default_params();
        let net = Net::flat([0.0; crate::net::N_OUT]);
        for (x, y) in [(10, 40), (40, 60), (80, 70)] {
            for frag in [frag::Frag::Small, frag::Frag::Shop] {
                let err = corals
                    .add_frag_of(&w.cfg, [&w.grid, &w.front], &mut ledger, species, 0, net.clone(), Layer::Rock, x, y, 0, &p, frag)
                    .unwrap_err();
                assert!(err.contains("is not set as a frag"), "{err}");
            }
        }
        assert_eq!(corals, w.corals);
        assert_eq!(ledger.imported, Elements::default());
    }

    #[test]
    fn a_frag_cannot_be_set_into_a_polyp() {
        let (w, _) = with_a_polyp();
        let p = Params::default_params();
        for k in &w.corals.colonies[0].cells {
            let (x, y) = (k.x as usize, k.y as usize);
            let err = w.corals.can_place([&w.grid, &w.front], 0, Layer::Rock, x, y, &p).unwrap_err();
            assert!(err.contains("is not open water") || err.contains("another colony stands within 2 cells"), "{err}");
            // nor beside it
            for (nx, ny) in [(x + 2, y), (x.saturating_sub(2), y)] {
                if let Err(err) = w.corals.can_place([&w.grid, &w.front], 0, Layer::Rock, nx, ny, &p) {
                    assert!(!err.contains("as many coral patches"), "{err}");
                } else {
                    panic!("a frag set 2 cells from a polyp at ({nx}, {ny})");
                }
            }
        }
    }
}
