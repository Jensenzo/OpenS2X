//! Models of the game drawn from a project's own files
//! (`docs/extending.md`, "Replacing a model"). A project lists
//! [`ModelReplacement`]s; at the start they are sorted once by what they
//! replace ([`Replacements`]), which the drawing code asks. With an empty
//! list every answer is none and every model is the install's.

use super::SHARED;
use std::path::PathBuf;

/// A model of the game drawn from a project's own binary glTF file
/// (`.glb`), where and as the game draws what it replaces: its place, turn
/// and size, growing and sinking, shadows, the day's light. What the file
/// must hold depends on the target (`docs/extending.md`, "Replacing a
/// model"). Of two for the same target the later wins.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelReplacement {
    /// What is drawn with it.
    pub target: ModelTarget,
    /// The model: its path below the install (`data/...`, any case), found
    /// in the asset folders first, as the install's files.
    pub model: String,
    /// A lighter model with the same outline (a figure's with the same
    /// nodes, points and clips), drawn while the thing is small on the
    /// screen; a tree's or a figure's only. Default none: the model at
    /// every size.
    pub far: Option<String>,
    /// The far version is drawn below this share of the view's height: a
    /// tree's longest side as it stands, grows or lies, a figure's standing
    /// height. Default none: [`TREE_FAR_BELOW`], [`FIGURE_FAR_BELOW`].
    pub far_below: Option<f32>,
    /// The images of the file (and of its far version) keep their size and
    /// have no smaller copies, read to the nearest texel: for a palette
    /// whose cells a project's shader counts in texels. Default false: the
    /// sides rounded up to powers of two, with mips.
    pub keep_image_size: bool,
    /// What only one kind of target has. Default nothing.
    pub options: ModelOptions,
}

/// What a [`ModelReplacement`] replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModelTarget {
    /// A building type by its name in the rules (`bp_setName`'s: `Spring`
    /// the well, a project type's own), for every tribe: drawn with the
    /// model in place of its graphics name's entry (`bp_setGfxName`, which
    /// stays as the rules have it, so neither the rules nor a save's mark
    /// change).
    Building(String),
    /// A tree kind by its name in the rules (`dp_setName`'s: `BirchA`,
    /// `FirB`, ...): in place of its graphics name's element.
    Tree(String),
    /// A kind of thing lying on the map by its name in the rules: a deposit
    /// kind's `dp_setName` that is not a tree (`Field01`,
    /// `StoneResourceA01` .. the six states of a stone pile, each its own
    /// kind) or a doodad type's `dd_setName` (`bush01`, `rock 1`,
    /// `Coal (few)`, ...).
    Object(String),
    /// A settler kind by its name in the rules: `Carrier` the road carriers
    /// (of every tribe), a profession's job name for the others. The file is
    /// a figure of rigid parts that turn at their joints, moved by clips of
    /// its own, chosen by the motion the game asks for.
    Figure(String),
    /// An animal kind by its name in the rules (`an_setName`'s: `Deer`,
    /// `Rabbit`, `Elk`), drawn as a figure as a settler's (`Figure`) but
    /// holding nothing: no point `attach_hand`, no load. Its motions:
    /// `Stand`, `Walk` and `Dying` (once, while the hunter's shot runs).
    Animal(String),
    /// The ships of every tribe, once finished (being built, the install's
    /// site model stands), drawn as a figure as a settler's but holding
    /// nothing, the owner's colour on the palette's team swatch. Its
    /// motions: `Stand` at rest, `Walk` while it sails; the engine keeps
    /// its bobbing on the water.
    Ship,
    /// A model file of the install by its path below it
    /// (`data/map/objects/flag.GR2`; any case, either slash), wherever the
    /// game draws that file.
    File(String),
}

/// What only one kind of [`ModelTarget`] has. One set for another kind is
/// an error at the start.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelOptions {
    /// A building's: the type whose site model stands while this one is
    /// built, by its graphics name (`Lumberjack`: the woodcutter's, of the
    /// builder's tribe); the house rises out of the ground inside it as the
    /// original's do (GFX-OBJ-2.6b). Default none: no site model, only the
    /// rising house.
    pub site_of: Option<String>,
    /// A building's: the effect (`data/scripts/effects/<name>.pfx`) that
    /// rises from the model's point `anchor_smoke` while the building works
    /// (`Smoke`). Default none: no smoke.
    pub smoke: Option<String>,
    /// A tree's: how a young one grows. Default the original's rule.
    pub growth: TreeGrowth,
    /// A tree's: the model drawn in place of the tree once it lies felled
    /// (GFX-ANIM-3.8a), tipped, turned and sized as the tree, and sinking
    /// as the tree would by its own box (3.8c); made standing, as the tree
    /// is. Default none: the tree itself lies and sinks.
    pub felled: Option<String>,
    /// A tree's: a model standing at the tree's foot, turned and sized as
    /// the tree, from the moment the tree starts to fall until it is gone.
    /// Default none: no stump.
    pub stump: Option<String>,
    /// A figure's: the engine's clips (`Stand`, `Walk`, `WalkCarry`, ...)
    /// played by clips of the file's own names: (the engine's, the file's).
    /// Default none: the file's clips by the engine's names.
    pub clips: Vec<(String, String)>,
    /// A figure's: the node the carried ware hangs at when the file has no
    /// point `attach_hand` (a point is added under it). Default none.
    pub hand: Option<String>,
    /// A figure's: load pieces of its own: (the carried item by the game's
    /// item name, `Wood`, `Plank`, `IronOre`, ...; a `.glb` file below the
    /// install). The game's ware or tool of that name is drawn as the piece
    /// at the hand; one not listed as the game's item. Default none.
    pub loads: Vec<(String, String)>,
    /// A figure's: the model itself holds the load (a log in the carrier's
    /// arms): no ware or tool is drawn at the hand. The figure still plays
    /// its carrying clips. Default false.
    pub own_load: bool,
    /// A figure's: each figure's looping clips start at a share of the clip
    /// of its own (from its id, in eighths), so that figures at the same
    /// clip are not in step. Default false: in step.
    pub out_of_step: bool,
}

/// The scale of a young tree of size s (0 .. 1, its growth).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeGrowth {
    /// The original's (GFX-ANIM-3.8b): height s, width min(3 s, 1); a
    /// third-grown tree has its full crown.
    #[default]
    Original,
    /// Height s, width the square root of s: a third-grown tree is 0.58
    /// wide; both reach the full tree at s = 1.
    RootWidth,
}

/// The default switch to a tree's far version: a quarter of the view's
/// height. The size is the tree's longest side over the view's height at the
/// tree's depth (not its foreshortened picture): in a 16:9 view (29.4
/// degrees high, GFX-VIEW-3.5) a grown 10 m tree is 16 to 25 percent at the
/// farthest zoom (top to bottom of the view), so far there, and 22 to 33
/// percent at the default zoom, so full there but along the far edge; 33
/// percent and more at closer zooms.
pub const TREE_FAR_BELOW: f32 = 0.25;

/// The default switch to a figure's far version: 4 percent of the view's
/// height (43 pixels of a 1080-pixel view). The size is the figure's
/// standing height over the view's height at its depth, as the trees'
/// ([`TREE_FAR_BELOW`]): in the middle of the view a figure 2.15 high is
/// drawn about 46 pixels high at the default zoom (21.4 pixels a unit) and 36
/// at the farthest (16.8), so the far version shows at the farthest zoom and
/// along the far edge of the default's.
pub const FIGURE_FAR_BELOW: f32 = 0.04;

impl ModelReplacement {
    /// `target` drawn with `model`, with no far version and no options.
    pub fn new(target: ModelTarget, model: &str) -> Self {
        Self {
            target,
            model: model.into(),
            far: None,
            far_below: None,
            keep_image_size: false,
            options: ModelOptions::default(),
        }
    }

    /// A building type's model.
    pub fn building(name: &str, model: &str) -> Self {
        Self::new(ModelTarget::Building(name.into()), model)
    }

    /// A tree kind's model.
    pub fn tree(name: &str, model: &str) -> Self {
        Self::new(ModelTarget::Tree(name.into()), model)
    }

    /// A map object kind's model.
    pub fn object(name: &str, model: &str) -> Self {
        Self::new(ModelTarget::Object(name.into()), model)
    }

    /// A settler kind's figure.
    pub fn figure(name: &str, model: &str) -> Self {
        Self::new(ModelTarget::Figure(name.into()), model)
    }

    /// An animal kind's figure.
    pub fn animal(name: &str, model: &str) -> Self {
        Self::new(ModelTarget::Animal(name.into()), model)
    }

    /// The ships' figure.
    pub fn ship(model: &str) -> Self {
        Self::new(ModelTarget::Ship, model)
    }

    /// A model file of the install drawn as `model`.
    pub fn file(original: &str, model: &str) -> Self {
        Self::new(ModelTarget::File(original.into()), model)
    }

    /// What of this replacement its target does not have.
    fn misplaced(&self) -> Option<&'static str> {
        let o = &self.options;
        let building = matches!(self.target, ModelTarget::Building(_));
        let tree = matches!(self.target, ModelTarget::Tree(_));
        // A settler's figure holds wares; an animal's or ship's is a
        // figure that holds nothing.
        let holds = matches!(self.target, ModelTarget::Figure(_));
        let figure = holds || matches!(self.target, ModelTarget::Animal(_) | ModelTarget::Ship);
        [
            (tree || figure, self.far.is_some(), "far"),
            (tree || figure, self.far_below.is_some(), "far_below"),
            (building, o.site_of.is_some(), "site_of"),
            (building, o.smoke.is_some(), "smoke"),
            (tree, o.growth != TreeGrowth::default(), "growth"),
            (tree, o.felled.is_some(), "felled"),
            (tree, o.stump.is_some(), "stump"),
            (figure, !o.clips.is_empty(), "clips"),
            (holds, o.hand.is_some(), "hand"),
            (holds, !o.loads.is_empty(), "loads"),
            (holds, o.own_load, "own_load"),
            (figure, o.out_of_step, "out_of_step"),
        ]
        .into_iter()
        .find(|(has, set, _)| *set && !has)
        .map(|(_, _, name)| name)
    }
}

/// A building type's replaced model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReplacedBuilding {
    pub building: String,
    pub model: String,
    pub site_of: Option<String>,
    pub smoke: Option<String>,
}

/// A tree kind's replaced model.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReplacedTree {
    pub tree: String,
    pub model: String,
    pub far: Option<String>,
    pub far_below: f32,
    pub growth: TreeGrowth,
    pub felled: Option<String>,
    pub stump: Option<String>,
}

/// A map object kind's replaced model.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReplacedObject {
    pub object: String,
    pub model: String,
}

/// A settler kind's, an animal kind's or the ships' replaced figure.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReplacedFigure {
    /// The kind's name (the ships': `Ship`).
    pub figure: String,
    /// A settler's: it holds wares at its point `attach_hand`.
    pub holds: bool,
    pub model: String,
    pub far: Option<String>,
    pub far_below: f32,
    pub clips: Vec<(String, String)>,
    pub hand: Option<String>,
    pub loads: Vec<(String, String)>,
    pub own_load: bool,
    pub out_of_step: bool,
}

/// A replaced model file of the install.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReplacedFile {
    pub original: String,
    pub model: String,
}

/// The steps of a figure's own phase offset (`out_of_step`).
pub(crate) const FIGURE_PHASES: u32 = 8;

impl ReplacedFigure {
    /// The file carried at the hand for the item `item` whose game model is
    /// `game`: the figure's piece for the item, else the game's. (With
    /// `own_load` the view draws neither; the figure still carries.)
    pub fn held(&self, item: Option<&str>, game: Option<String>) -> Option<String> {
        let Some(item) = item else {
            return game;
        };
        self.loads
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(item))
            .map(|(_, file)| file.clone())
            .or(game)
    }

    /// The share of a looping clip a figure of id `id` starts at: 0 unless
    /// it is `out_of_step`.
    pub fn phase_offset(&self, id: u64) -> f32 {
        if !self.out_of_step {
            return 0.0;
        }
        // A spread of the id (Fibonacci hashing) into the steps.
        let h = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        (h % FIGURE_PHASES as u64) as f32 / FIGURE_PHASES as f32
    }
}

/// The projects' replacements by what they replace.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Replacements {
    pub buildings: Vec<ReplacedBuilding>,
    pub trees: Vec<ReplacedTree>,
    pub objects: Vec<ReplacedObject>,
    pub figures: Vec<ReplacedFigure>,
    pub animals: Vec<ReplacedFigure>,
    pub ships: Vec<ReplacedFigure>,
    pub files: Vec<ReplacedFile>,
    /// The files whose images keep their size ([`file_key`]).
    pub kept_images: Vec<String>,
}

impl Replacements {
    /// `models` by what they replace, in the order given; an option its
    /// target does not have is an error naming both.
    pub fn new(models: Vec<ModelReplacement>) -> Result<Self, String> {
        let mut out = Self::default();
        for m in models {
            if let Some(option) = m.misplaced() {
                return Err(format!("{}: {:?} takes no `{option}`", m.model, m.target));
            }
            if m.keep_image_size {
                out.kept_images
                    .extend(std::iter::once(&m.model).chain(&m.far).map(|f| file_key(f)));
            }
            let ModelReplacement {
                target,
                model,
                far,
                far_below,
                options: o,
                ..
            } = m;
            match target {
                ModelTarget::Building(building) => out.buildings.push(ReplacedBuilding {
                    building,
                    model,
                    site_of: o.site_of,
                    smoke: o.smoke,
                }),
                ModelTarget::Tree(tree) => out.trees.push(ReplacedTree {
                    tree,
                    model,
                    far,
                    far_below: far_below.unwrap_or(TREE_FAR_BELOW),
                    growth: o.growth,
                    felled: o.felled,
                    stump: o.stump,
                }),
                ModelTarget::Object(object) => out.objects.push(ReplacedObject { object, model }),
                ModelTarget::Figure(_) | ModelTarget::Animal(_) | ModelTarget::Ship => {
                    let (list, figure, holds) = match target {
                        ModelTarget::Figure(name) => (&mut out.figures, name, true),
                        ModelTarget::Animal(name) => (&mut out.animals, name, false),
                        _ => (&mut out.ships, SHIP.to_owned(), false),
                    };
                    list.push(ReplacedFigure {
                        figure,
                        holds,
                        model,
                        far,
                        far_below: far_below.unwrap_or(FIGURE_FAR_BELOW),
                        clips: o.clips,
                        hand: o.hand,
                        loads: o.loads,
                        own_load: o.own_load,
                        out_of_step: o.out_of_step,
                    })
                }
                ModelTarget::File(original) => out.files.push(ReplacedFile { original, model }),
            }
        }
        Ok(out)
    }

    /// The first of the figures', objects' and files' models that cannot be
    /// drawn (so that the start stops with its name, not a hole in the map).
    pub fn unusable(&self, folders: &[PathBuf], root: &std::path::Path) -> Result<(), String> {
        unusable_figure(folders, root, &self.figures)?;
        unusable_figure(folders, root, &self.animals)?;
        unusable_figure(folders, root, &self.ships)?;
        let felled = self
            .trees
            .iter()
            .flat_map(|t| t.felled.iter().chain(&t.stump));
        let models = self
            .objects
            .iter()
            .map(|l| l.model.as_str())
            .chain(felled.map(String::as_str));
        unusable_model(
            folders,
            root,
            models.chain(self.files.iter().map(|s| s.model.as_str())),
        )
    }

    /// Whether the images of the model file `file` keep their size.
    pub fn keeps_images(&self, file: &str) -> bool {
        !self.kept_images.is_empty() && self.kept_images.contains(&file_key(file))
    }
}

/// A file's key: lower case, forward slashes.
fn file_key(file: &str) -> String {
    file.replace('\\', "/").to_ascii_lowercase()
}

/// The buildings' replaced models (none until `install`).
pub(crate) fn replaced_buildings() -> &'static [ReplacedBuilding] {
    SHARED.get().map_or(&[][..], |s| &s.models.buildings[..])
}

/// The trees' replaced models (none until `install`).
pub(crate) fn replaced_trees() -> &'static [ReplacedTree] {
    SHARED.get().map_or(&[][..], |s| &s.models.trees[..])
}

/// The map objects' replaced models (none until `install`).
pub(crate) fn replaced_objects() -> &'static [ReplacedObject] {
    SHARED.get().map_or(&[][..], |s| &s.models.objects[..])
}

/// The settlers' replaced figures (none until `install`).
pub(crate) fn replaced_figures() -> &'static [ReplacedFigure] {
    SHARED.get().map_or(&[][..], |s| &s.models.figures[..])
}

/// The animals' replaced figures (none until `install`).
pub(crate) fn replaced_animals() -> &'static [ReplacedFigure] {
    SHARED.get().map_or(&[][..], |s| &s.models.animals[..])
}

/// The ships' replaced figures (none until `install`).
pub(crate) fn replaced_ships() -> &'static [ReplacedFigure] {
    SHARED.get().map_or(&[][..], |s| &s.models.ships[..])
}

/// The name a ships' figure goes by.
const SHIP: &str = "Ship";

/// Whether the images of the model file `file` keep their size (false until
/// `install`).
pub(crate) fn keeps_images(file: &str) -> bool {
    SHARED.get().is_some_and(|s| s.models.keeps_images(file))
}

/// The project's model drawn for the install's file `file`, if a project
/// replaced it (the last of a file wins).
pub(crate) fn replaced_file_of(file: &str) -> Option<&'static str> {
    let files = &SHARED.get()?.models.files;
    if files.is_empty() {
        return None;
    }
    replaced_in(files, file)
}

/// The model `files` draw for `file`.
pub(crate) fn replaced_in<'a>(files: &'a [ReplacedFile], file: &str) -> Option<&'a str> {
    let key = file_key(file);
    files
        .iter()
        .rev()
        .find(|s| file_key(&s.original) == key)
        .map(|s| s.model.as_str())
}

/// The figure drawing a settler kind (`Carrier`, a job's name), if a project
/// gave one (the last of a kind wins).
pub(crate) fn replaced_figure_of(kind: &str) -> Option<&'static ReplacedFigure> {
    replaced_figures().iter().rev().find(|l| l.figure == kind)
}

/// The figure drawing an animal kind (`Deer`), if a project gave one (the
/// last of a kind wins).
pub(crate) fn replaced_animal_of(kind: &str) -> Option<&'static ReplacedFigure> {
    replaced_animals().iter().rev().find(|l| l.figure == kind)
}

/// The figure drawing the ships, if a project gave one (the last wins).
pub(crate) fn replaced_ship() -> Option<&'static ReplacedFigure> {
    replaced_ships().last()
}

/// The figure whose model or far version is `file`.
pub(crate) fn replaced_figure_of_model(file: &str) -> Option<&'static ReplacedFigure> {
    let all = [replaced_figures(), replaced_animals(), replaced_ships()];
    all.into_iter()
        .flat_map(|list| list.iter().rev())
        .find(|l| l.model == file || l.far.as_deref() == Some(file))
}

/// The first of the figures' files that cannot be drawn: as
/// [`unusable_model`], and a figure lacking what its contract asks
/// (`models3d::figure::lacks`). The error starts with the file's name.
pub(crate) fn unusable_figure(
    folders: &[PathBuf],
    root: &std::path::Path,
    figures: &[ReplacedFigure],
) -> Result<(), String> {
    for figure in figures {
        for model in std::iter::once(&figure.model).chain(&figure.far) {
            let path = s2_assets::find_in(folders, root, model)
                .map_err(|e| format!("{model}: not found ({e})"))?;
            let data = crate::files::read(&path).map_err(|e| format!("{model}: {e}"))?;
            let mut glb = s2_assets::glb::load(&data).map_err(|e| format!("{model}: {e}"))?;
            crate::render::models3d::figure::prepare(&mut glb, figure);
            if let Some(lack) = crate::render::models3d::figure::lacks(&glb, figure.holds) {
                return Err(format!("{model}: {lack}"));
            }
        }
    }
    Ok(())
}

/// The first of `models` that cannot be drawn: not found in `folders` or
/// below `root`, or not a model the reader takes. The error starts with the
/// file's name.
pub(crate) fn unusable_model<'a>(
    folders: &[PathBuf],
    root: &std::path::Path,
    models: impl IntoIterator<Item = &'a str>,
) -> Result<(), String> {
    for model in models {
        let path = s2_assets::find_in(folders, root, model)
            .map_err(|e| format!("{model}: not found ({e})"))?;
        let data = crate::files::read(&path).map_err(|e| format!("{model}: {e}"))?;
        let glb = s2_assets::glb::load(&data).map_err(|e| format!("{model}: {e}"))?;
        if glb.meshes.is_empty() {
            return Err(format!("{model}: the file holds no mesh"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::options::replaced_model;

    /// The one replacement of a list of one, by what it replaces.
    fn one(m: ModelReplacement) -> Replacements {
        Replacements::new(vec![m]).expect("options of its target")
    }

    // The drawing code's tests make theirs as a project does.
    impl ReplacedBuilding {
        pub(crate) fn new(name: &str, model: &str) -> Self {
            one(ModelReplacement::building(name, model))
                .buildings
                .remove(0)
        }
    }
    impl ReplacedTree {
        pub(crate) fn new(name: &str, model: &str) -> Self {
            one(ModelReplacement::tree(name, model)).trees.remove(0)
        }
    }
    impl ReplacedObject {
        pub(crate) fn new(name: &str, model: &str) -> Self {
            one(ModelReplacement::object(name, model)).objects.remove(0)
        }
    }
    impl ReplacedFigure {
        pub(crate) fn new(name: &str, model: &str) -> Self {
            one(ModelReplacement::figure(name, model)).figures.remove(0)
        }
    }

    // spec: none (model replacements: an empty list replaces nothing, whatever is asked: every model is the install's)
    #[test]
    fn no_replacement_replaces_nothing() {
        assert!(crate::extend::Extensions::default().models.is_empty());
        assert_eq!(Replacements::new(Vec::new()), Ok(Replacements::default()));
        assert!(replaced_buildings().is_empty() && replaced_trees().is_empty());
        assert!(replaced_objects().is_empty() && replaced_figures().is_empty());
        assert!(replaced_animals().is_empty() && replaced_ships().is_empty());
        assert_eq!(replaced_animal_of("Deer"), None);
        assert_eq!(replaced_ship(), None);
        assert_eq!(replaced_file_of("data/map/objects/flag.GR2"), None);
        assert_eq!(replaced_figure_of("Carrier"), None);
        assert!(!keeps_images("data/any.glb"));
        // The model tables of the install stay as they are.
        let mut tables = s2_assets::model_tables::ModelTables::default();
        crate::render::models3d::project::add_replaced_buildings(&mut tables, &[]);
        assert!(tables.buildings.is_empty());
    }

    // spec: none (an animal kind's and the ships' figures: sorted by what they replace, holding nothing; a hand or load on them is an error)
    #[test]
    fn animal_and_ship_figures() {
        let deer = one(ModelReplacement::animal("Deer", "deer.glb"));
        assert_eq!(deer.animals[0].figure, "Deer");
        assert!(!deer.animals[0].holds && deer.figures.is_empty());
        let ship = one(replaced_model("ship:Ship=ship.glb,clip=Walk:sail").unwrap());
        assert_eq!(ship.ships[0].figure, "Ship");
        assert_eq!(ship.ships[0].clips, [("Walk".into(), "sail".into())]);
        assert!(!ship.ships[0].holds);
        assert!(replaced_model("ship:Boat=ship.glb").is_err());
        let elk = replaced_model("animal:Elk=elk.glb,far=elk_far.glb,out-of-step").unwrap();
        assert_eq!(elk.target, ModelTarget::Animal("Elk".into()));
        for bad in ["animal:Deer=d.glb,hand=paw", "ship:Ship=s.glb,own-load"] {
            let m = replaced_model(bad).unwrap();
            assert!(Replacements::new(vec![m]).is_err(), "{bad}");
        }
        assert!(one(ModelReplacement::figure("Carrier", "c.glb")).figures[0].holds);
        // A tree's felled model and stump: a tree's only.
        let birch = one(replaced_model("tree:BirchA=b.glb,felled=t.glb,stump=s.glb").unwrap());
        let birch = &birch.trees[0];
        assert_eq!(
            (birch.felled.as_deref(), birch.stump.as_deref()),
            (Some("t.glb"), Some("s.glb"))
        );
        let on_a_figure = replaced_model("animal:Deer=d.glb,stump=s.glb").unwrap();
        assert!(Replacements::new(vec![on_a_figure]).is_err());
    }

    // spec: none (a model file of the install replaced by its path in any case and either slash; the last wins; none: as it is)
    #[test]
    fn a_replaced_model_file() {
        let files = Replacements::new(vec![
            ModelReplacement::file("data/map/objects/limes.GR2", "data/models/stone.glb"),
            ModelReplacement::file("data/map/objects/flag.GR2", "data/models/flag_a.glb"),
            ModelReplacement::file("DATA/MAP/OBJECTS/FLAG.gr2", "data/models/flag.glb"),
        ])
        .expect("no options")
        .files;
        assert_eq!(
            replaced_in(&files, r"data\map\objects\flag.GR2"),
            Some("data/models/flag.glb")
        );
        assert_eq!(
            replaced_in(&files, "data/map/objects/limes.gr2"),
            Some("data/models/stone.glb")
        );
        assert_eq!(replaced_in(&files, "data/map/objects/rock.GR2"), None);
    }

    // spec: none (a file's images keep their size when its replacement says so, its far version's too)
    #[test]
    fn the_images_kept_at_their_size() {
        let mut m = ModelReplacement::tree("BirchA", "data/models/t.glb");
        m.far = Some("data/models/t_far.glb".into());
        assert!(!one(m.clone()).keeps_images("data/models/t.glb"));
        m.keep_image_size = true;
        let r = one(m);
        assert!(r.keeps_images(r"Data\Models\T.glb") && r.keeps_images("data/models/t_far.glb"));
        assert!(!r.keeps_images("data/models/other.glb"));
    }

    // spec: none (an option its target does not have is an error, not ignored)
    #[test]
    fn an_option_belongs_to_its_target() {
        let mut m = ModelReplacement::object("bush01", "b.glb");
        m.far = Some("b_far.glb".into());
        assert_eq!(
            Replacements::new(vec![m]).expect_err("far"),
            "b.glb: Object(\"bush01\") takes no `far`"
        );
        for text in [
            "tree:BirchA=t.glb,smoke=Smoke",
            "building:Spring=s.glb,hand=h",
            "figure:Carrier=c.glb,growth=root",
            "file:data/x.GR2=x.glb,far-below=0.1",
        ] {
            let m = replaced_model(text).expect("parses");
            assert!(Replacements::new(vec![m]).is_err(), "{text}");
        }
    }

    // spec: none (--replace-model <target>:<name>=<file>[,<option>...])
    #[test]
    fn the_replace_model_switch() {
        let mut spring = ModelReplacement::building("Spring", "data/b/facets.glb");
        assert_eq!(
            replaced_model("building:Spring=data/b/facets.glb").as_ref(),
            Ok(&spring)
        );
        spring.options.site_of = Some("Lumberjack".into());
        spring.options.smoke = Some("Smoke".into());
        spring.keep_image_size = true;
        assert_eq!(
            replaced_model(
                "building:Spring=data/b/facets.glb,site=Lumberjack,smoke=Smoke,keep-image-size"
            ),
            Ok(spring)
        );
        let mut birch = ModelReplacement::tree("BirchA", "birch.glb");
        birch.far = Some("birch_far.glb".into());
        birch.far_below = Some(0.2);
        birch.options.growth = TreeGrowth::RootWidth;
        assert_eq!(
            replaced_model("tree:BirchA=birch.glb,far=birch_far.glb,far-below=0.2,growth=root"),
            Ok(birch)
        );
        assert_eq!(
            one(replaced_model("tree:FirA=f.glb").expect("parses")).trees[0].far_below,
            TREE_FAR_BELOW
        );
        assert_eq!(
            replaced_model("object:Coal (few)=data/signs/coal_s.glb"),
            Ok(ModelReplacement::object(
                "Coal (few)",
                "data/signs/coal_s.glb"
            ))
        );
        let mut carrier = ModelReplacement::figure("Carrier", "c.glb");
        carrier.far = Some("c_far.glb".into());
        carrier.options = ModelOptions {
            clips: vec![("Walk".into(), "walk_cycle".into())],
            hand: Some("load".into()),
            loads: vec![
                ("Wood".into(), "data/models/load_log.glb".into()),
                ("IronOre".into(), "o.glb".into()),
            ],
            own_load: true,
            out_of_step: true,
            ..ModelOptions::default()
        };
        assert_eq!(
            replaced_model(
                "figure:Carrier=c.glb,far=c_far.glb,clip=Walk:walk_cycle,hand=load,load=Wood:data/models/load_log.glb,load=IronOre:o.glb,own-load,out-of-step"
            ),
            Ok(carrier)
        );
        assert_eq!(
            one(replaced_model("figure:Miner=m.glb").expect("parses")).figures[0].far_below,
            FIGURE_FAR_BELOW
        );
        assert_eq!(
            replaced_model("file:data/map/objects/limes.GR2=data/s.glb"),
            Ok(ModelReplacement::file(
                "data/map/objects/limes.GR2",
                "data/s.glb"
            ))
        );
        for bad in [
            "Spring=s.glb",
            "house:Spring=s.glb",
            "building:Spring",
            "building:=s.glb",
            "building:Spring=",
            "building:Spring=s.glb,site=",
            "building:Spring=s.glb,colour=red",
            "tree:FirA=f.glb,far-below=-1",
            "tree:FirA=f.glb,growth=fast",
            "figure:Carrier=c.glb,clip=Walk",
            "figure:Carrier=c.glb,clip=:x",
            "figure:Carrier=c.glb,own",
            "figure:Carrier=c.glb,load=Wood",
            "file:data/x.GR2",
            "file:=data/s.glb",
        ] {
            let e = replaced_model(bad).expect_err(bad);
            assert!(e.starts_with(&format!("--replace-model {bad}: ")), "{e}");
        }
    }
}
