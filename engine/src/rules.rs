//! Every number in the rules. Written by `export.py` from the Python source, so change it there and not here.
use serde::{Deserialize, Serialize};

/// The rules. They can be changed for one world, so they are passed around instead of being built in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub genome: Genome,
    pub body: Body,
    pub metabolism: Metabolism,
    pub nerves: Nerves,
    pub mating: Mating,
    pub creatures: Creatures,
    pub museum: Museum,
    pub starters: Starters,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Genome {
    pub max_genes: f64,
    /// Chance for each value to be nudged
    pub point_rate: f64,
    /// Standard deviation of a nudge
    pub point_size: f64,
    /// Chance for each value to be replaced outright
    pub reset_rate: f64,
    /// Genes whose 'kind' is below this build the nervous system instead of the body.
    pub nerve_below: f64,
    /// And those from there to here set how the body runs instead of adding to it (see metabolism.py).
    pub metabolism_below: f64,
    pub wiring_rate: f64,
    pub nerve_run_rate: f64,
    /// Chance per offspring that a run of genes is duplicated, deleted or moved, or that a new gene is inserted.
    pub structural_rates: [f64; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Body {
    pub max_parts: f64,
    pub max_repeat: f64,
    pub hue_bins: f64,
    pub leaf_scent: f64,
    /// How far off an ear hears an ordinary noise, per unit of its length
    pub hears: f64,
    /// Scales how far every eye sees
    pub eye_power: f64,
    /// Above 1, so a body can breathe fully with only part of its lungs or gills
    pub breath: f64,
    /// Length of whisker that feels a current half as well as any could
    pub whisker_half: f64,
    /// Gill area, per unit of mass, that leaves half the room for lungs
    pub gill_half: f64,
    /// How well a body of mass 1 breathes through its skin; falls with mass squared
    pub skin: f64,
    /// How much a unit of leaf area slows a body, where a unit of mass is 2
    pub leaf_drag: f64,
    /// Water held per unit of trunk mass
    pub water_store: f64,
    pub max_steps_back: f64,
    /// Wood that takes a plant half as high as any can grow
    pub wood_half: f64,
    /// Thrust of a flagellum per unit of length, on a weightless body. A speck can only just beat the current with it
    pub lash: f64,
    /// Mass at which that has halved. Bigger bodies need fins
    pub lash_mass: f64,
    /// Length of flagella, all told, that gives half the thrust any number could. They get in each other's way, and without that a speck with a bunch of them outswims every fish, and finds food by sheer speed
    pub tangle: f64,
    /// Thrust of a fin per unit of its length and width
    pub paddle: f64,
    /// Weight of roots, per unit of mass, that keeps half a plant safe underground
    pub buried_half: f64,
    /// Scales, per unit of mass, that halve what passes through the skin
    pub scale_half: f64,
    /// Gland area, per unit of mass, that gives half the effect of most of them
    pub secreted: f64,
    /// Broth takes a filter to feed on, and jaws leave no room for one: whatever turns its filter into a mouth has to live by biting. This is the filter, compared with the body's mass, that gets half as much as any could, and how much the largest gets.
    pub filter_half: f64,
    /// Broth takes a filter to feed on, and jaws leave no room for one: whatever turns its filter into a mouth has to live by biting. This is the filter, compared with the body's mass, that gets half as much as any could, and how much the largest gets.
    pub filtered: f64,
    /// What a filter catches can't soak far into a body. Specks live on it, but past this mass it soon runs out: at twice it, about 1/17 is left. That keeps a place for the simplest life, which everything else feeds on in the end.
    pub soak_depth: f64,
    /// What a filter catches can't soak far into a body. Specks live on it, but past this mass it soon runs out: at twice it, about 1/17 is left. That keeps a place for the simplest life, which everything else feeds on in the end.
    pub soak_cliff: f64,
    /// Leaves that share a body with a mouth do worse at being leaves, as a flytrap's do. This is the most of its share of the light that a mouth can cost, and the mouth, compared with the leaves, that costs half as much.
    pub trap_shade: f64,
    /// Leaves that share a body with a mouth do worse at being leaves, as a flytrap's do. This is the most of its share of the light that a mouth can cost, and the mouth, compared with the leaves, that costs half as much.
    pub trap_half: f64,
    /// How much better jaws in between do than the average of the two extremes, which 1 would give them. It lets a grazer get by while its line turns to flesh. Much more, and a gut for everything would be good at both.
    pub gut_bend: f64,
    /// Least and most length, then width, of each of `KINDS`.
    pub sizes: [[f64; 4]; 19],
    /// How heavy each of `KINDS` is for its size.
    pub density: [f64; 19],
    /// Energy each of `KINDS` uses per unit of mass, just to stay alive.
    pub upkeep: [f64; 19],
    /// A gene makes the first of `KIND_ORDER` whose limit is above its kind value.
    pub kind_limits: [f64; 19],
    /// What each of `SECRETIONS` costs, compared with poison.
    pub secretions: [f64; 6],
    /// A root trunk has the first of `MARKINGS` whose limit is above its value.
    pub markings: [f64; 6],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Metabolism {
    /// The fastest metabolism runs this many times faster than usual, and the slowest slower
    pub pace_reach: f64,
    /// How steeply feeding rises with pace. Upkeep rises in step with it, so running fast only pays where food is plentiful
    pub pace_feeds: f64,
    /// And how steeply speed does,
    pub pace_moves: f64,
    /// And water lost,
    pub pace_thirst: f64,
    /// And aging
    pub pace_ages: f64,
    /// How many times more the strongest muscles spend per step
    pub power_reach: f64,
    /// How steeply speed rises with that
    pub power_moves: f64,
    /// Most energy an ordinary creature can hold, in multiples of its build cost
    pub store: f64,
    pub store_reach: f64,
    /// What a store twice as big adds to upkeep
    pub store_upkeep: f64,
    /// Energy needed to try breeding, in multiples of build cost
    pub breed_at: f64,
    pub breed_reach: f64,
    /// What a newborn starts with, in multiples of its build cost
    pub child_energy: f64,
    pub child_reach: f64,
    /// What a newborn weighs, as a share of its full weight
    pub birth_size: f64,
    pub birth_reach: f64,
    /// What being fully able to go dormant adds to upkeep
    pub dormant_upkeep: f64,
    /// Share of all activity that the deepest dormancy stops
    pub deepest: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Nerves {
    pub max_weight: f64,
    pub max_bias: f64,
    /// The weakest that wire can be. Anything weaker counts as no wire
    pub faint: f64,
    /// The strongest that first wire can be, either way
    pub first_weight: f64,
    /// Share of useless new wires that are plugged into something the body has instead
    pub sensible: f64,
    /// How often a creature that has both an eye and jaws for the first time is wired to turn toward what it sees. Jaws strip a place bare and then have to find another, and hardly any lasted long enough to work that out by chance.
    pub jaws_steer: f64,
    /// Chance per offspring of a weak new wire between things the body has
    pub sprout_rate: f64,
    /// Chance per offspring of a neuron growing in the middle of a wire
    pub split_rate: f64,
    /// Chance per offspring of losing each nerve gene. It keeps nervous systems from growing just because they can: with nothing selecting, DNA stays about as long as without splits and sprouts.
    pub wither_rate: f64,
    /// The bottom third of the nerve range makes neurons, the rest wires
    pub neuron_below: f64,
    /// How hard limbs work with nothing else wired to them, in a neutral mood
    pub innate_go: f64,
    /// How much a good mood slows it down, and a bad one speeds it up
    pub rest: f64,
    /// How much doing better lifts mood, and pain lowers it
    pub from_gain: f64,
    /// How much doing better lifts mood, and pain lowers it
    pub from_harm: f64,
    /// And how much a smell getting stronger lifts it
    pub from_smell: f64,
    /// Tumbling when mood is neither good nor bad
    pub restless: f64,
    /// A mouth bites whatever tastes good. Genes that reach the mouth adjust this habit instead of replacing it, so a first weak wire there leaves a creature able to eat. (Without any, the world works the mouth itself.)
    pub bite_habit: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Mating {
    /// Chance of crossing over to the other parent at each gene they share
    pub cross_rate: f64,
    /// How fast the chance of a child falls as DNA differs: likeness ** PICKY
    pub picky: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Creatures {
    /// World units per body unit
    pub scale: f64,
    /// Energy to grow one unit of mass
    pub build_cost: f64,
    /// How much heavier each multiple of its build cost makes it, held beyond an ordinary store
    pub fat_weight: f64,
    /// Energy per tick just for existing, for the largest bodies
    pub base_upkeep: f64,
    /// Mass at which it is half that. A flat price would starve every small eater
    pub base_mass: f64,
    pub upkeep_rate: f64,
    /// Per nerve gene, so useless wiring has a small price. A speck pays about 0.02 in all
    pub nerve_upkeep: f64,
    /// Energy per unit of mass per unit moved, with ordinary muscles
    pub move_cost: f64,
    /// And whose ability to digest flesh is this close. Any looser, and the first of a line to turn to flesh take the grazers around them for family, and starve among them
    pub kin_diet: f64,
    pub bite_strength: f64,
    /// Extra damage per unit of spike when attacking with a mouth
    pub spike_strength: f64,
    /// How fast a bite weakens on bigger flesh: twice the size, 1 / 2 ** BIG_GUARD the damage
    pub big_guard: f64,
    /// How well the broadest jaws bite live flesh, compared with the narrowest. Otherwise a crowd of grazers eats any cousin whose jaws have changed enough for it to look like a stranger, and nothing gets to be a hunter
    pub blunt: f64,
    /// And how well the narrowest do, compared with a bite of leaves
    pub keen: f64,
    /// Share of its speed that prey loses while the narrowest jaws have hold of it. Bigger prey loses less
    pub seize: f64,
    /// Ticks that a bite holds it for. The least it can be is the ticks between bites
    pub seized_for: f64,
    /// What a wound from the narrowest jaws goes on to bleed, compared with the bite that made it. Nothing heals meanwhile
    pub bleeds: f64,
    /// Share of its bleeding that stops per tick
    pub clots: f64,
    /// Harm per tick from each unit of poison that the narrowest jaws leave in a bite, in a body of mass 1
    pub venom: f64,
    /// Share of it that wears off per tick
    pub venom_fades: f64,
    /// Share of its health lost per tick below which a wound has closed
    pub wound_closed: f64,
    /// Ticks after its last bite that an animal dying of its wounds still counts as hunted down
    pub credit: f64,
    /// Share of its life after which an animal starts to slow down
    pub prime: f64,
    /// Share of its speed and healing that is gone by the end
    pub frail: f64,
    /// How full of energy an animal has to be, as a share of its store, to let live prey be
    pub sated: f64,
    /// Each unit of spike lets a hunter tackle flesh this much bigger, in multiples of itself
    pub spike_reach: f64,
    /// Damage per unit of mass when defending
    pub ram_strength: f64,
    /// Energy per unit of mass per tick of defending, with ordinary muscles: like moving 5 units
    pub fight_cost: f64,
    /// Sizes a body passes through, the last one full-grown
    pub growth_steps: f64,
    /// Energy it keeps when it grows, in multiples of what its bigger body cost
    pub grow_reserve: f64,
    /// The simplest life is everyone's food, and lasts by breeding faster than it is eaten. These are for the tiniest bodies, and fade out around this mass when full-grown. Breeding is held back by energy, not time, so mostly they save energy.
    pub speck: f64,
    /// Share of the usual cost of growing a body that they are spared
    pub speck_saves: f64,
    /// And of the time it takes to grow up
    pub speck_haste: f64,
    /// Share of its natural lifespan that growing up takes at the least, from the smallest size
    pub childhood: f64,
    /// Ticks an attacker is remembered
    pub attack_memory: f64,
    /// Radius of the largest pile of remains
    pub max_heap: f64,
    /// Share of a parent's energy it can pass on per tick
    pub feed_rate: f64,
    /// A parent stops feeding below this multiple of its build cost
    pub feed_reserve: f64,
    /// Share of fed energy that reaches the child
    pub feed_kept: f64,
    /// A child is full at this multiple of its build cost
    pub full_child: f64,
    /// Ticks a creature still counts as moving after it stops
    pub motion_memory: f64,
    /// How fast a mouth feeds with no nerves to work it, compared with biting
    pub absorb: f64,
    /// Share of its leaves that no grazer can get at. Without any, a stripped plant could never earn enough to grow back
    pub buds: f64,
    /// Share of its leaves below which a plant counts as stripped
    pub bare: f64,
    /// How well stems and roots feed a grazer, compared with leaves. A speck is so soft that it is all food
    pub stem_food: f64,
    /// Share of digestion an all-leaf body loses. Otherwise a leaf with a mouth gets the best of both lives and nothing ever gives up its leaves
    pub leafy_gut: f64,
    /// The biggest live animal a mouth can hold without a chase, compared with its owner
    pub mouthful: f64,
    /// How fast its grip fails on anything bigger: twice that size, 1 / 2 ** SLIPS
    pub slips: f64,
    /// Energy it must earn, in multiples of its build cost, before its own diet says what it is; until then it counts as whatever its parent was
    pub proven: f64,
    /// Typical space a seed needs from the nearest plant
    pub sprout_gap: f64,
    /// Typical distance a newborn can land from its parent
    pub scatter: f64,
    /// Energy, in multiples of what its body cost, below which it is short of it
    pub hungry: f64,
    /// Typical, in ticks
    pub lifespan: f64,
    /// The longest-lived kinds live this many times longer, and the shortest shorter
    pub life_reach: f64,
    /// How steeply upkeep rises with lifespan: 10 times the life costs 10 ** REPAIR times
    pub repair: f64,
    /// How much of that rise a body all of wood is spared
    pub wood_lasts: f64,
    /// And how much one that is all underground is
    pub roots_last: f64,
    /// How much poison each unit of antidote deals with
    pub antidote: f64,
    /// Share of all digestion that the most tolerant gut gives up
    pub tolerant_gut: f64,
    /// How much stronger a full lure makes a smell
    pub scent_lure: f64,
    /// And a full stink
    pub scent_stink: f64,
    /// And being mostly eaten
    pub scent_blood: f64,
    /// How fast a stink turns from a find to a warning as the nose gets near
    pub foul: f64,
    /// Speed that is one ordinary noise, for a body of NOISY_MASS
    pub noisy_pace: f64,
    pub noisy_mass: f64,
    /// What calling and clicking add
    pub call_noise: f64,
    /// What calling and clicking add
    pub click_noise: f64,
    pub loudest: f64,
    /// What each of them costs, as a share of upkeep
    pub voice_cost: f64,
    /// Damage per unit of poison to whatever bites
    pub poison_strength: f64,
    /// Protection from scales, compared with armor
    pub scale_armor: f64,
    /// The best seed throwers reach this many times further than typical
    pub seed_reach: f64,
    /// Share that markings add to upkeep
    pub pigment: f64,
    /// How far off camouflage is noticed, compared with a plain body, while it keeps still
    pub blend: f64,
    /// And while it moves, which gives it away
    pub blend_moving: f64,
    /// And how far off stripes are, moving or not
    pub glare: f64,
    /// Creatures whose trunks are this close in color look like family
    pub kin_hue: f64,
    /// Share of its energy a creature living on light gets by eating before it is no mere plant
    pub mixed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Museum {
    pub max_fossils: f64,
    /// Chance that a death leaves a fossil. Wet ground buries bodies before they rot, and animals are favored because plants outnumber them about twenty to one.
    pub dry_chance: f64,
    pub wet_chance: f64,
    pub animal_bonus: f64,
    /// Chance of a child, per try, below which two creatures can't be one species
    pub apart: f64,
    /// Raise this when names change, so that those in older runs are brought up to date
    pub names: f64,
    /// Newborns that starve at once would fill the museum
    pub min_age: f64,
}

/// DNA to begin a world with, as flat lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Starters {
    /// The simplest thing that can live, and the ancestor of everything: a speck with a filter, a gill and a flagellum.
    pub soaker: Vec<f64>,
    /// The same speck with a leaf for its filter.
    pub germ: Vec<f64>,
    /// All it takes to turn one into the other.
    pub first_leaf: Vec<f64>,
    /// A plain land plant.
    pub plant: Vec<f64>,
    /// It needs no roots.
    pub water_plant: Vec<f64>,
    /// A plain grazer on legs.
    pub ancestor: Vec<f64>,
    /// The same animal for water.
    pub fish: Vec<f64>,
    /// It has long legs, far-seeing eyes, narrow jaws and spikes.
    pub hunter: Vec<f64>,
}
