//! What every number in the rules means. Their values are in `rules.json`, so change them there. A new one goes in both.
use serde::{Deserialize, Serialize};

/// The rules. They can be changed for one world, so they are passed around instead of being built in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub partmap: Partmap,
    pub genome: Genome,
    pub body: Body,
    pub metabolism: Metabolism,
    pub nerves: Nerves,
    pub mating: Mating,
    pub creatures: Creatures,
    pub museum: Museum,
    pub terrain: Terrain,
    pub world: World,
    pub chronicle: Chronicle,
    pub starters: Starters,
    pub usual: crate::settings::Settings,
    /// Worked out from `partmap`.
    #[serde(skip)]
    pub map: crate::partmap::Map,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Partmap {
    pub left: f64,
    pub wide: f64,
    pub high: f64,
    /// How far in from the border, compared with the middle, a part is full size
    pub full_from: f64,
    /// The length and width of a part at the very border, compared with full size
    pub rudiment: f64,
    /// How far inside the border a new kind of part starts, which outlasts rounding in an address
    pub edge: f64,
    /// The region of each of `REGION_ORDER`: its site across and up, its weight, and its middle across and up.
    pub regions: [[f64; 5]; 23],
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
    /// The same for each step on the map of parts, where nothing is ever moved outright
    pub drift_rate: f64,
    /// The same for each step on the map of parts, where nothing is ever moved outright
    pub drift_size: f64,
    /// Genes whose 'kind' is below this build the nervous system instead of the body.
    pub nerve_below: f64,
    /// And those from there to here set how the body runs instead of adding to it (see `metabolism.rs`).
    pub metabolism_below: f64,
    pub wiring_rate: f64,
    pub nerve_run_rate: f64,
    /// How often a new mouth starts out at the front, where most animals have theirs. Mutation can still move it
    pub front: f64,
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
    /// Leafiness at which half of a body's tissue is stem and not flesh. A first leaf changes next to nothing
    pub green_at: f64,
    /// Share of its speed that a body all of stem loses
    pub stiff: f64,
    /// And of the upkeep of its trunks and limbs, which have no muscle to feed
    pub stem_saves: f64,
    /// And how much a unit of tentacle does, trailing in the water
    pub tentacle_drag: f64,
    /// Holdfast, per unit of mass, that keeps half of any movement from happening
    pub hold_half: f64,
    /// Threads, per unit of mass, that send spores half as far as any could
    pub spore_half: f64,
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
    /// Broth takes a filter to feed on, and jaws crowd it out, each unit of them as much as this many of filter. A first tiny mouth has to leave most of it working, or it starves its owner long before it is of any use.
    pub jaws_crowd: f64,
    /// How many times worse an ordinary full-grown mouth is at it for its size than the least of them
    pub jaws_shut: f64,
    /// And each unit of tentacles and threads
    pub stings_crowd: f64,
    /// And each unit of tentacles and threads
    pub threads_crowd: f64,
    /// This is the filter, compared with the body's mass, that gets half as much as any could, and how much the largest gets.
    pub filter_half: f64,
    /// This is the filter, compared with the body's mass, that gets half as much as any could, and how much the largest gets.
    pub filtered: f64,
    /// What a filter catches can't soak far into a body. Specks live on it, but past this mass it soon runs out: at twice it, about 1/17 is left. That keeps a place for the simplest life, which everything else feeds on in the end.
    pub soak_depth: f64,
    /// What a filter catches can't soak far into a body. Specks live on it, but past this mass it soon runs out: at twice it, about 1/17 is left. That keeps a place for the simplest life, which everything else feeds on in the end.
    pub soak_cliff: f64,
    /// Leaves that share a body with a mouth do worse at being leaves, as a flytrap's do. This is the most of its share of the light that a mouth can cost, and the mouth, compared with the leaves, that costs half as much.
    pub trap_shade: f64,
    /// Leaves that share a body with a mouth do worse at being leaves, as a flytrap's do. This is the most of its share of the light that a mouth can cost, and the mouth, compared with the leaves, that costs half as much.
    pub trap_half: f64,
    /// Threads grow in the dark and damp, and overgrow the leaves of a body that has both. This is the most of its share of the light that they can cost, and the threads, compared with the leaves, that cost half as much. A first sliver costs next to nothing.
    pub moldy: f64,
    /// Threads grow in the dark and damp, and overgrow the leaves of a body that has both. This is the most of its share of the light that they can cost, and the threads, compared with the leaves, that cost half as much. A first sliver costs next to nothing.
    pub moldy_half: f64,
    /// How much better jaws in between do than the average of the two extremes, which 1 would give them. It lets a grazer get by while its line turns to flesh. Much more, and a gut for everything would be good at both.
    pub gut_bend: f64,
    /// Past this far from broad to narrow, jaws soon stop being any good at grinding leaves, so that a hunter has to live by hunting. Those of a grazer lose next to nothing. And how many times worse than broad ones the narrowest crowd out a filter: they strain nothing either.
    pub cutters: f64,
    /// Past this far from broad to narrow, jaws soon stop being any good at grinding leaves, so that a hunter has to live by hunting. Those of a grazer lose next to nothing. And how many times worse than broad ones the narrowest crowd out a filter: they strain nothing either.
    pub cutters_cliff: f64,
    pub cutters_crowd: f64,
    /// The first bit of a mouth does the most good, and each more adds less: an eighth of the size has half the bite. An ordinary full-grown one, this big, bites as hard as it is large. Were the least of them as feeble as it is small, nothing would ever get as far as a bigger one.
    pub gape: f64,
    /// The first bit of a mouth does the most good, and each more adds less: an eighth of the size has half the bite. An ordinary full-grown one, this big, bites as hard as it is large. Were the least of them as feeble as it is small, nothing would ever get as far as a bigger one.
    pub small_bites: f64,
    /// What the best jaws for each get out of leaves and flesh
    pub leaf_food: f64,
    /// What the best jaws for each get out of leaves and flesh
    pub flesh_food: f64,
    /// And what jaws made for grinding get out of flesh. A kill is a feast for anything that manages one, so that animals take to it when they get the chance. The hard part is the killing, and that is what narrow jaws are for
    pub torn: f64,
    /// How much of all that counts
    pub side_uses: f64,
    /// Least and most length, then width, of each of `KINDS`.
    pub sizes: [[f64; 4]; 23],
    /// How heavy each of `KINDS` is for its size.
    pub density: [f64; 23],
    /// Energy each of `KINDS` uses per unit of mass, just to stay alive.
    pub upkeep: [f64; 23],
    /// What parts do besides their main job: for each of `SIDES`, which of `KINDS`, and how well compared with the part made for it.
    pub sides: [Vec<(usize, f64)>; 9],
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
    /// How fast everything moves by itself, compared with what its body allows. An experiment: 1 is the usual
    pub all_speed: f64,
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
    /// How much faster than it swims an animal with the narrowest jaws shifts to get them onto live prey that touches it
    pub lunge: f64,
    /// How much more its own kill is worth to it than other dead meat, or it would leave most of it for the next live prey
    pub finishes: f64,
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
    /// Share of wood above which the dead have nothing left worth picking out
    pub bare_wood: f64,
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
    /// Damage per tick from each unit of tentacle, to soft flesh that touches it in the water
    pub sting_strength: f64,
    /// How close to a part something has to be to count as touching it
    pub touch: f64,
    /// Share of its speed that prey no bigger than its captor loses in tentacles
    pub stun: f64,
    /// How well tentacles work on the dead, which don't set them off
    pub scraps: f64,
    /// Share of its catch that a body can keep with no jaws, only what tentacles pass to the skin
    pub stung_kept: f64,
    /// Share of what threads take up that feeds their owner
    pub threads_keep: f64,
    /// Energy in each unit of ripe fruit
    pub fruit_holds: f64,
    /// How ripe the fruit has to be, as a share of that, for anything to pick it
    pub fruiting: f64,
    /// Share of a fruit that any mouth gets the good of. It is made to be eaten
    pub fruit_kept: f64,
    /// How strongly each unit of energy in it smells, compared with a unit of mass
    pub fruit_scent: f64,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Terrain {
    /// Of a medium world
    pub width: f64,
    /// Of a medium world
    pub height: f64,
    pub tile: f64,
    /// Share of the world under water
    pub water_share: f64,
    /// Share of the land that is rocky
    pub rock_share: f64,
    /// Ticks between weather updates
    pub weather_every: f64,
    /// Share of soil moisture kept per update
    pub drying: f64,
    /// Chance of a new storm per update, in a medium world
    pub storm_chance: f64,
    /// Share of the way back to its natural fertility a place goes per update
    pub renewal: f64,
    /// Share of its fertility a water tile trades with its neighbors per update
    pub mixing: f64,
    /// Moisture a storm adds per update
    pub storm_wets: f64,
    /// How far around a vent the broth wells up
    pub vent_reach: f64,
    /// How far a vent creeps per tick. In the life of a speck that is about as far as it reaches
    pub vent_speed: f64,
    /// Ticks before they set off. The first cells can hardly swim, and would be left behind
    pub vents_wait: f64,
    /// How far it turns per update, in radians
    pub vent_turns: f64,
    /// Energy it adds to each tile there per update
    pub vent_yield: f64,
    /// The most energy a tile can hold as broth
    pub most_broth: f64,
    /// Share of it kept per update
    pub broth_lasts: f64,
    /// How far above and below the usual waterline counts as shore, where the tides don't reach further
    pub shore: f64,
    /// How far one drifts per tick, at most. Slow enough to leave behind, if you know which way to go
    pub bloom_speed: f64,
    /// Ticks it takes to come up, and to fade
    pub bloom_fades: f64,
    /// Poison pools in a medium world, which stay where they are
    pub pools: f64,
    /// How far they keep from where broth wells up, or they would kill the first life
    pub pools_clear: f64,
    /// Share of the world where the ground is as good as it can be, in patches
    pub thicket: f64,
    /// And how good the rest is, compared with that
    pub bare: f64,
    /// Swarms of krill in a medium world, which is what broth away from the vents gathers into
    pub swarms: f64,
    /// Share of the broth elsewhere that joins them per update
    pub swarm_gathers: f64,
    /// How far one swims per tick, a little faster than the current
    pub swarm_speed: f64,
    /// Its radius
    pub swarm_reach: f64,
    /// How far it turns per update, in radians
    pub swarm_turns: f64,
    /// How far the main current carries things per tick. A speck can swim a little faster
    pub current: f64,
    /// How strongly it keeps to one bed. At 0 it would fill the sea
    pub channel: f64,
    /// Share of the open sea where it runs at full strength
    pub stream: f64,
    /// Most rounds of working it out
    pub settling: f64,
    /// Share of the main current's pace below which water is calm enough for a vent
    pub calm: f64,
    /// Share of the open sea that eddies reach
    pub eddies: f64,
    /// Ticks from one high tide to the next, about three in a lifetime
    pub tide_every: f64,
    /// Ticks from one midnight to the next
    pub day_every: f64,
    /// Ticks from one spring to the next, about two lifetimes of the first creatures
    pub year_every: f64,
    /// Least and most radius of a poison bloom.
    pub bloom_sizes: [f64; 2],
    /// Least and most radius of a poison pool.
    pub pool_sizes: [f64; 2],
    /// Least and most ticks from when a bloom appears until it is gone.
    pub bloom_lasts: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct World {
    /// Size of a grid square; also the patch plants compete for light in
    pub cell: f64,
    /// Energy reaching each grid square per tick
    pub light: f64,
    /// How well a newborn's leaves compete for light with those already there
    pub seedling: f64,
    /// How much more light each leaf gets on a plant with more of them, which spread over those of its smaller neighbors
    pub overtops: f64,
    /// Age at which they compete as equals
    pub established: f64,
    /// Leaf area that catches half the light in a square
    pub leaf_half: f64,
    /// Share of light lost at full depth
    pub deep_shade: f64,
    /// Water lost per tick per unit of leaf area
    pub thirst: f64,
    /// Water gained per tick per unit of root area in wet soil
    pub drink: f64,
    /// Share of full health lost per tick with no breath at all
    pub choke: f64,
    /// Age when parent and child stop recognizing each other
    pub young_until: f64,
    /// How far apart they can sense each other
    pub care_range: f64,
    /// How far in front the ground is felt out
    pub look_ahead: f64,
    /// How many times as much the children of the most hard-pressed parents mutate. Some bacteria do this when starving: copying with care pays when life is good, and trying something new when it isn't
    pub stress_mutates: f64,
    /// How hard a parent's life has to have been since its last child, for its young to be sure of some change to their nerves
    pub stressed: f64,
    /// Weak wires that each of the first cells has, all different
    pub first_wires: f64,
    /// Ticks between checks on how life is going
    pub strain_every: f64,
    /// Ticks for a hard time to mostly tell, and to mostly get over one. It has to last, as nothing breeds until it has the energy, and by then the worst is over
    pub strain_takes: f64,
    /// Ticks for a hard time to mostly tell, and to mostly get over one. It has to last, as nothing breeds until it has the energy, and by then the worst is over
    pub strain_lasts: f64,
    /// Where one kind of creature stays, what ails it builds up in the ground and the water, as pests do under a tree of their own kind. Nothing else minds, so others can move in, and it gets away by moving on, thinning out or turning into something else. A kind is the first word of a name: there are hundreds of species at a time, and with a new one for every small mutation none would be around for long enough. ticks between checks on who has been where
    pub wear_every: f64,
    /// How wide each patch of ground is that is counted by itself
    pub wear_patch: f64,
    /// Ticks in which each creature on a patch adds 1 to the wear for its kind
    pub wear_takes: f64,
    /// Ticks that it takes to fade to about a third
    pub wear_lasts: f64,
    /// Wear that does no harm
    pub wear_free: f64,
    /// How much more it takes to stay alive, per unit of wear beyond that
    pub wears: f64,
    /// Compared with the breeder; too high and good DNA decays faster than it spreads
    pub mutation_rate: f64,
    /// Share of its natural lifespan before a creature can breed
    pub mature: f64,
    /// How many times more light the tallest plants can claim, on top of their own share
    pub tall: f64,
    /// Water an animal loses per tick on land per unit of skin, less on damp ground
    pub skin_thirst: f64,
    /// Share of that saved on the wettest ground
    pub damp_saves: f64,
    /// Water in food, per unit of energy
    pub food_water: f64,
    /// Share of full health lost per tick with no water left
    pub parch: f64,
    /// In a medium world. Keeps the simulation responsive
    pub max_population: f64,
    /// Share of that which plants and broth feeders can fill. There are so many that they would leave no room for animals to breed
    pub filled: f64,
    /// Share of full health regained per tick
    pub heal_rate: f64,
    /// No healing with less energy than this multiple of the build cost
    pub heal_reserve: f64,
    /// With less energy than this multiple of its build cost, and falling, it goes dormant if it can,
    pub dormant_at: f64,
    /// Or with less than this share of its water,
    pub parched: f64,
    /// Or when it is this far from breathing at all
    pub stifled: f64,
    /// And this much energy wakes it early
    pub wake_at: f64,
    /// Ticks it stays dormant before looking about again
    pub spell: f64,
    /// Ticks it looks about for
    pub watch: f64,
    /// Ticks between attempts
    pub breed_wait: f64,
    /// How near two creatures have to be to breed together
    pub mate_range: f64,
    /// Energy each must have left afterwards, in multiples of its build cost
    pub mate_reserve: f64,
    /// Most of those near enough that one looks into
    pub suitors: f64,
    /// What a child costs a parent on its own, compared with what two would split
    pub lone_cost: f64,
    /// Extra energy to throw seeds the typical distance, as a share of the child's price
    pub seed_cost: f64,
    /// Degrees a full tumble turns, on average, per tick
    pub tumble: f64,
    /// Ticks between decisions of a creature with only innate nerves. The rest think every tick, but how life is going, and where a tumble leaves them, change at this pace for all, and all move every tick. Any difference here makes a first wire a handicap, however useful, and then nothing evolves nerves
    pub twitch_every: f64,
    /// Share of its pain that lasts from one such time to the next
    pub ache: f64,
    /// How quickly a creature's sense of its income, now and lately, is updated
    pub recent: f64,
    /// How quickly a creature's sense of its income, now and lately, is updated
    pub usual: f64,
    /// Ticks between feeds for a mouth with no nerves to work it
    pub sip_every: f64,
    /// Ticks between turns of anything rooted in the ground, which live through them all at once. It goes nowhere, so it has little to miss, and it saves a lot of work. The two above have to be multiples of this
    pub rooted_every: f64,
    /// Depth at which roots can no longer touch the bottom
    pub root_reach: f64,
    /// Root area that gets half of what the silt there offers
    pub root_half: f64,
    /// Fertility a tile gains per unit of energy that rots there
    pub feeds_soil: f64,
    /// Fertility a tile loses per unit of energy grown there. Less than comes back, since most of what a plant catches is burned to stay alive
    pub uses_soil: f64,
    /// Share of the usual energy that a rooted plant gets from its meals. Like a sundew,
    pub trap_energy: f64,
    /// And leaves with a mouth among them waste this much of the light that it costs them, even alone
    pub trap_waste: f64,
    /// It eats mostly for what its soil lacks: this share of a meal is fertilizer to it
    pub trap_feeds: f64,
    /// Fertilizer that it takes to grow one unit of energy
    pub fed_used: f64,
    /// How much of it, in multiples of its full build cost, makes up for half of what the soil lacks
    pub fed_half: f64,
    /// A filter catches what the water brings through it, so it goes by how fast water passes: by swimming, or by holding fast in a current. what one that just hangs there gets, compared with a first cell going at its ease
    pub still: f64,
    /// How much more it could get if water shot through it
    pub flow: f64,
    /// Water going past, in units per tick, that brings half of that
    pub flow_half: f64,
    /// Energy per tick that each unit of fruit takes up until it is ripe
    pub ripens: f64,
    /// Energy that each unit of mouth picks per tick
    pub picks: f64,
    /// Places around the carrier that a seed may land in, before it falls by its parent like any other
    pub seed_tries: f64,
    /// Ticks that seeds stay with whatever ate the fruit
    pub carried_for: f64,
    /// Energy that each unit of threads takes from the dead per tick. Rotting is slow: jaws strip a body long before threads do, but not of its wood
    pub decay: f64,
    /// How fast something shifts sideways or back onto its food, compared with straight ahead
    pub sideways: f64,
    /// Share of the broth around it a creature soaks up per tick, for a body of mass 1
    pub soak: f64,
    /// Share of that which feeds it. It is thin fare, so there is something to gain by finding another way to live
    pub soak_kept: f64,
    /// Share of what plants grow in water that leaks out as broth
    pub leak: f64,
    /// Share of what rots or is wasted in water that turns to broth
    pub crumbs: f64,
    /// Share of a dead body that rots away per tick with nothing to eat it. Flesh lasts 3,000 ticks, about two lifetimes, so a fresh kill is a feast but old ones don't lie about for long
    pub rot: f64,
    /// How much slower dead wood rots than the rest. Only threads can live on it
    pub wood_lingers: f64,
    /// Ticks between piling up remains that lie on the same tile
    pub heap_every: f64,
    /// Light that remains block, as leaf area per unit of mass
    pub smother: f64,
    /// With less than this share of it left above ground, a plant is too low to see. Otherwise the nearest one keeps drawing the eye of whatever just ate it
    pub stump: f64,
    /// Creatures this close count as touching
    pub reach: f64,
    /// How close striped creatures must be to each other to confuse whoever is watching
    pub dazzle_range: f64,
    /// How many others it takes for the full effect
    pub dazzle_crowd: f64,
    /// Degrees they are misjudged by then, typically
    pub dazzle_error: f64,
    /// Degrees that nerves can ask to turn by
    pub max_turn: f64,
    /// Degrees that the smallest body can turn per tick, and the mass that turns half as fast
    pub nimble: f64,
    /// Degrees that the smallest body can turn per tick, and the mass that turns half as fast
    pub turn_mass: f64,
    /// Ticks that an animal goes on after something it has lost sight of, as while it swings round past a gap between its eyes
    pub attention: f64,
    /// Ticks that it takes no notice of something still that it touched and found no use as food, and the least use
    pub bored: f64,
    /// Ticks that it takes no notice of something still that it touched and found no use as food, and the least use
    pub useless: f64,
    /// How near something else has to be, compared with that, to draw it away
    pub distracts: f64,
    /// Amount of scent that smells half as strong as possible
    pub smell_half: f64,
    /// How strongly each unit of energy dissolved in the water smells, to what lives on it
    pub broth_smells: f64,
    /// Share of full health an animal loses per tick in the thick of a poison bloom. Healing takes half of that back near the edge. Plants don't mind it
    pub bloom_harm: f64,
    /// Ticks between checks for whether one has. It has to be a multiple of ROOTED_EVERY
    pub sicken_every: f64,
    /// And in the middle of a poison pool, which kills in about 35 ticks
    pub pool_harm: f64,
    /// How foul one smells from up close, as an amount of scent
    pub bloom_stinks: f64,
    /// Ticks between population samples
    pub sample_every: f64,
    pub max_samples: f64,
    /// Ticks between checks for a way of life that has died out
    pub wander_every: f64,
    /// How many arrive to restart it
    pub wanderers: f64,
    /// Chance per birth of the first leaf, while nothing in an origins world lives on light. That is in a medium world: small ones have fewer births, so each has a better chance. Plain mutation gets there too, but can take 40,000 ticks. Once the light is taken there are no more such gifts, so eaters are left to be eaters
    pub find_light: f64,
    /// How far eyes see at midnight, compared with noon
    pub night_sight: f64,
    /// How much brighter origins land is than its water, which dims light even near the top. Plants there still have to find water
    pub land_light: f64,
    /// Its light, compared with LIGHT. Specks need so little that in full light they fill the world, crowding costs nothing and eating gains nothing
    pub origins_light: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Chronicle {
    /// Ticks between looks at the world
    pub every: f64,
    /// When there are more, every other one is dropped
    pub max_samples: f64,
    /// Record holders kept for each feat
    pub champions: f64,
    /// Most fossils drawn on a page or listed in a report
    pub shown: f64,
    /// How many make a population rather than a few oddities
    pub group: f64,
}

/// DNA to begin a world with, as flat lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Starters {
    /// The simplest thing that can live, and the ancestor of everything: a speck with a filter, a gill and a flagellum.
    pub soaker: Vec<f64>,
    /// The same, with the mind of a simple animal, and a metabolism that is ordinary in every way, but free to change.
    pub first_cells: Vec<f64>,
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
