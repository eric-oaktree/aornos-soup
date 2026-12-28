"""Watch creatures evolve, or breed them by eye.

    uv run viewer.py            open the world in a browser
    uv run viewer.py --port N   use another port
    uv run viewer.py --load latest  go on with the last world
    uv run viewer.py --seed N   start the same world every time
    uv run viewer.py --blank    start with nothing alive
    uv run viewer.py --classic  start with ready-made plants and animals

The world is at /world, its fossils at /museum, the breeder at / and the creatures you keep at /zoo. The world only runs while a page
is open on it.

In the breeder, click an offspring to make it the next parent. The DNA is in the page address, so
the back button undoes a generation and a bookmark saves a creature.
"""
import argparse
import errno
import json
import math
import random
import secrets
import statistics
import threading
import time
import webbrowser
from collections import defaultdict
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

import chronicle
import health
import museum
import saves
import zoo
from body import SIDES, KINDS, body_plan, grow
from nerves import ACTIONS, FEELS, MOVERS, NEURONS, SENSES, SOURCES, TARGETS, NervousSystem, first_wires, inherit
from creatures import ANCESTOR, SCALE, WAYS, Creature, with_instinct
from drawing import decode, encode, frame, grazed, looks, svg
from genome import mutability, random_dna, split
from metabolism import TRAITS as METABOLIC
from settings import LENGTHS, SIZES, Settings, form
from terrain import CURRENT, MOST_BROTH, TILE, YEAR_EVERY
from world import FIRST_WIRES, World

LITTER = 15
RELEASED = 12       # copies added when a creature is released, unless another number is asked for
MOST_RELEASED = 200
MAX_FORM = 10_000   # most bytes a form may send
MAX_TICKS = 100     # most ticks one request may run
PATIENCE = 0.05     # seconds after which it answers with those it has run, so that a busy world still moves smoothly
DRIFT_STEPS = 24
SAVE_EVERY = 1000   # ticks between saves of the museum
KEEP_EVERY = 5000   # and of the world itself, which takes longer
WORTH_KEEPING = 200 # ticks a world has to have run to be kept when it's left
PORTS = 20          # how many ports to try before giving up
TRAITS = ('mass', 'speed', 'swim', 'grip', 'breathe_air', 'breathe_water', 'attack', 'bite',
          'digest_leaf', 'digest_flesh', 'armor', 'light', 'roots', 'buried', 'height', 'scales', 'poison', 'antidote', 'bitter', 'fussy', 'masked', 'lure', 'stink', 'hearing',
          'vision_range', 'vision_angle', 'smell_range', 'smell_sides', 'feels_current', *METABOLIC)

TYPES = {'.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.svg': 'image/svg+xml', '.woff2': 'font/woff2'}
STATIC = {f'/static/{file.name}': file for file in (Path(__file__).parent / 'static').iterdir() if file.suffix in TYPES}

# The breeder's own layout. The colors and the rest are in static/aornos.css.
STYLE = """
body { padding:16px 20px }
header { display:flex; flex-wrap:wrap; gap:6px 18px; align-items:center; margin-bottom:16px }
main { display:grid; grid-template-columns:minmax(240px,320px) 1fr; gap:20px; align-items:start }
@media (max-width:760px) { main { grid-template-columns:1fr } }
.grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(150px,1fr)); gap:10px }
.card { display:block; background:var(--card); border:1px solid var(--line); border-radius:8px;
  padding:8px; color:inherit; text-decoration:none }
a.card:hover, a.card:focus-visible { color:inherit; border-color:var(--go); outline:1px solid var(--go) }
.card svg { display:block; width:100%; height:auto; aspect-ratio:1 }
form button { margin-top:10px }
.fields { display:flex; flex-wrap:wrap; gap:0 6px; align-items:end } .fields label { flex:1 }
form input { display:block; width:100%; font:14px/1.45 var(--body); padding:4px 10px; border:1px solid var(--edge); border-radius:6px; background:var(--bg); color:var(--ink) }
.wide { max-width:480px }
h2 { font:400 18px/1.2 var(--display); margin:24px 0 8px } h2:first-of-type { margin-top:0 } h2, .card strong { overflow-wrap:anywhere }
details { margin-top:10px }
.new { color:var(--go); font-weight:600 }
h3 { font-size:14px; margin:10px 0 2px }
table { width:100%; border-collapse:collapse; margin-top:8px }
td { border-top:1px solid var(--line); padding:3px 0 } td:last-child { text-align:right; font-variant-numeric:tabular-nums }
"""


def describe(plan):
    return ', '.join(f'{n} {kind}' for n, kind in zip(plan, KINDS) if n) or 'nothing'


def idle(dna):
    """The (senses, actions) that a body lacks the parts for, as indexes. Wires to them do nothing."""
    parts = {part.kind for part in grow(dna)}
    lacking = {sense for organ, senses in FEELS.items() if organ not in parts for sense in senses}
    if parts & set(SIDES['feels']):
        lacking.discard('current')      # which a few other parts feel faintly
        lacking.discard('upstream side')
    unable = set() if parts & MOVERS else {'turn', 'go', 'tumble'}
    if 'mouth' not in parts:
        unable |= {'bite', 'bite family'}
    return {SENSES.index(sense) for sense in lacking}, {ACTIONS.index(action) for action in unable}


def network(nerves, dna):
    """Draw the nervous system: senses in use on the left, neurons in the middle, actions on the right.

    What it lacks the parts for is faded.
    """
    numb, unable = idle(dna)
    faint = ' opacity=".4"'
    used = sorted({s for s, _, _ in nerves.wires if s < len(SENSES)})
    slots = sorted(nerves.neurons)
    rows = max(len(used), len(ACTIONS), len(slots))
    height = rows * 18 + 8

    def column(count, row):
        return height * (row + 0.5) / count

    start = {s: (84, column(len(used), i)) for i, s in enumerate(used)}
    end = {t: (222, column(len(ACTIONS), t)) for t in range(len(ACTIONS))}
    for i, slot in enumerate(slots):
        # Later neurons sit further right, so forward wires read left to right.
        spot = 115 + 75 * (i + 0.5) / len(slots), column(len(slots), i)
        start[len(SENSES) + slot] = end[len(ACTIONS) + slot] = spot

    shapes = []
    for s, t, w in nerves.wires:
        (x1, y1), (x2, y2) = start[s], end[t]
        faded = ' opacity=".2"' if s in numb or t in unable else ''
        look = f'class="{"plus" if w > 0 else "minus"}"{faded} stroke-width="{0.5 + abs(w) * 0.6:.1f}"'
        if s >= len(SENSES) and t - len(ACTIONS) == s - len(SENSES):
            shapes.append(f'<circle cx="{x1:.0f}" cy="{y1 - 8:.0f}" r="6" fill="none" {look}/>')
        else:
            # Bend it past any neuron in its way, or it would seem to end there.
            bend, length = 0.0, math.hypot(x2 - x1, y2 - y1)
            for x, y in (start[len(SENSES) + slot] for slot in slots):
                along = ((x - x1) * (x2 - x1) + (y - y1) * (y2 - y1)) / length ** 2
                off = ((x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)) / length
                if (x, y) not in (start[s], end[t]) and 0 < along < 1 and abs(off) < 10:
                    bend = -math.copysign((12 - abs(off)) / (2 * along * (1 - along)), off)
                    bend = max(-40.0, min(40.0, bend))
            cx, cy = (x1 + x2) / 2 - (y2 - y1) / length * bend, (y1 + y2) / 2 + (x2 - x1) / length * bend
            shapes.append(f'<path d="M{x1:.0f} {y1:.0f}Q{cx:.0f} {cy:.0f} {x2:.0f} {y2:.0f}" fill="none" {look}/>')
    for s in used:
        shapes.append(f'<text x="80" y="{start[s][1] + 3:.0f}" text-anchor="end"{faint if s in numb else ""}>{SENSES[s]}</text>')
    for t, name in enumerate(ACTIONS):
        shapes.append(f'<text x="226" y="{end[t][1] + 3:.0f}"{faint if t in unable else ""}>{name}</text>')
    for slot in slots:
        x, y = start[len(SENSES) + slot]
        bias, activation = nerves.neurons[slot]
        shapes.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="5" class="neuron">'
                      f'<title>{NEURONS[slot]}: {activation}, bias {bias:+.1f}</title></circle>')
    return (f'<svg class="brain" viewBox="0 0 285 {height}" role="img" '
            f'aria-label="Nerve wiring, listed in full below">{"".join(shapes)}</svg>')


def wiring(dna, reflex=False):
    """The nervous system as a picture, with every number in a list folded away underneath.

    `reflex` is whether mouths feed by themselves in its world, unless a wire works them.
    """
    nerves = NervousSystem(dna)
    sips = reflex and not nerves.bites and any(part.kind == 'mouth' for part in grow(dna))
    lines = [f'{NEURONS[slot]}: {activation}, bias {bias:+.1f}'
             for slot, (bias, activation) in sorted(nerves.neurons.items())]
    lines += [f'{SOURCES[s]} → {TARGETS[t]} {w:+.1f}'
              for s, t, w in sorted(nerves.wires, key=lambda wire: -abs(wire[2]))]
    neurons = f'{len(nerves.neurons)} neuron{"" if len(nerves.neurons) == 1 else "s"}'
    return (f'<h3>Nervous system: {neurons}, {len(nerves.wires)} wires</h3>{network(nerves, dna)}'
            f'<div class="note"><span class="key plus"></span> encourages '
            f'<span class="key minus"></span> discourages. Faded: it lacks the part for it.'
            f'{" No wire works its mouth, so it bites whatever food it touches." if sips else ""}</div>'
            f'<details><summary>Every number</summary><div class="note">{"<br>".join(lines)}</div></details>')


def card(dna, previous_plan, title=''):
    parts = grow(dna)
    plan = body_plan(parts)
    change = '<span class="new">new body plan</span>' if plan != previous_plan else 'same body plan'
    return (f'<a class="card" href="/?dna={encode(dna)}">{svg(parts)}'
            f'<div>{title}{change}</div><div class="note">{describe(plan)}</div></a>')


def page(heading, links, content, title='Creature breeder'):
    nav = ' '.join(f'<a href="{href}">{label}</a>' for label, href in links)
    return f'''<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>{title} · Aornos Soup</title>
<link rel="icon" href="/static/logo.svg" type="image/svg+xml">
<script src="/static/theme.js"></script>
<link rel="stylesheet" href="/static/aornos.css">
<style>{STYLE}</style>
<header>
  <div class="brand"><img src="/static/logo.svg" alt=""><h1><span>Aornos Soup</span>{heading}</h1></div>
  {nav}
  <label class="theme">Theme <select id="theme"><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
</header>
{content}
</html>'''


def _links(code):
    return [('New litter', f'/?dna={code}'), ('Drift from here', f'/drift?dna={code}'),
            ('Random creature', '/random'), ('Start over', '/'), ('World', '/world'), ('Zoo', '/zoo'), ('Museum', '/museum'), ('World health', '/health')]


def abilities(dna):
    rows = ''.join(f'<tr><td>{k.replace("_", " ")}</td><td>{v:.1f}</td></tr>' for k, v in Creature(dna).vitals.items())
    return f'<table>{rows}</table>'


def breed_page(dna, rng=random):
    parts = grow(dna)
    plan = body_plan(parts)
    litter = ''.join(card(inherit(dna, rng), plan) for _ in range(LITTER))
    return page('Pick the next parent', _links(encode(dna)),
                f'<main><div class="card">{svg(parts)}<strong>Parent</strong>'
                f'<div class="note">{len(split(dna))} genes: {describe(plan)}</div>{abilities(dna)}{wiring(dna)}'
                f'<form method="post" action="/world/release?dna={encode(dna)}">'
                f'<button>Release {RELEASED} into the world</button></form>'
                f'<form method="post" action="/zoo/keep?dna={encode(dna)}"><button>Add to zoo</button></form></div>'
                f'<div class="grid">{litter}</div></main>')


def drift_page(dna, rng=random):
    """One random child per generation, with nothing choosing between them."""
    code = encode(dna)
    cards = []
    plan = body_plan(grow(dna))
    for step in range(DRIFT_STEPS):
        if step:
            dna = inherit(dna, rng)
        cards.append(card(dna, plan, f'Gen {step}: '))
        plan = body_plan(grow(dna))
    links = [('Drift again', f'/drift?dna={code}'), ('Back to breeding', f'/?dna={code}')]
    return page(f'{DRIFT_STEPS - 1} generations of random drift', links, f'<div class="grid">{"".join(cards)}</div>')


ZOO_LINKS = [('World', '/world'), ('Breeder', '/'), ('Museum', '/museum'), ('World health', '/health')]


def zoo_page():
    """Every creature that was kept, then those that are always there."""
    def exhibit(found):
        parts = grow(found['dna'])
        about = f'<i>{escape(found["species"])}</i>' if found['name'] != found['species'] else ''
        note = describe(body_plan(parts)) if found['kept'] else escape(found['origin'])
        return (f'<a class="card" href="/zoo?id={found["key"]}">{svg(parts)}<strong>{escape(found["name"])}</strong>'
                f'<div class="note">{about}</div><div class="note">{note}</div></a>')

    kept = ''.join(exhibit(found) for found in zoo.kept())
    kept = f'<div class="grid">{kept}</div>' if kept else (
        '<p>Nothing yet. Click a creature in the <a href="/world">world</a> and choose <b>Add to zoo</b>, or breed one in the <a href="/">breeder</a>.</p>')
    starters = ''.join(exhibit(zoo.read(key)) for key in zoo.STARTERS)
    return page('Zoo', ZOO_LINKS, f'<h2>Kept by you</h2>{kept}<h2>Always here</h2><div class="grid">{starters}</div>', 'Zoo')


def exhibit_page(key):
    """One creature of the zoo, and what can be done with it."""
    found = zoo.read(key)
    dna, parts = found['dna'], grow(found['dna'])
    own = ''
    if found['kept']:
        own = (f'<form method="post" action="/zoo/rename?id={key}"><div class="fields"><label class="note">Name'
               f'<input name="name" maxlength="{zoo.LONGEST}" value="{escape(found["name"])}"></label><button>Rename</button></div></form>'
               f'<details><summary>Remove from zoo</summary><form method="post" action="/zoo/remove?id={key}">'
               f'<div class="note">This can’t be undone. Those already released stay in their world.</div><button>Remove it</button></form></details>')
    since = time.strftime('Kept %Y-%m-%d. ', time.localtime(found['kept'])) if found['kept'] else ''
    species = f'<div><i>{escape(found["species"])}</i></div>' if found['species'] not in ('', found['name']) else ''
    return page(escape(found['name']), [('Whole zoo', '/zoo'), *ZOO_LINKS],
                f'<main><div class="card">{svg(parts)}{species}'
                f'<div class="note">{since}{escape(found["origin"])}</div>'
                f'<div class="note">{len(split(dna))} genes: {describe(body_plan(parts))}</div>'
                f'<form method="post" action="/zoo/release?id={key}"><div class="fields"><label class="note">How many'
                f'<input type="number" name="count" min="1" max="{MOST_RELEASED}" value="{RELEASED}" required></label>'
                f'<button>Release into the world</button></div></form>'
                f'<p><a href="/?dna={encode(dna)}">Open in breeder</a></p>{own}</div>'
                f'<div class="card wide">{wiring(dna)}<h3>Abilities</h3>{abilities(dna)}</div></main>', escape(found['name']))


def makeup(c):
    """What a creature was born with, as {trait: number}. Nothing here changes during its life."""
    found = {'Genes': len(split(c.dna)), 'Hue': c.hue * 360, 'Mutation rate': mutability(c.dna), 'Can live about': c.longevity}
    found |= {f'{kind.capitalize()} parts': n for kind, n in zip(KINDS, body_plan(c.parts))}
    found |= {trait.replace('_', ' ').capitalize(): c.adult[trait] for trait in TRAITS}
    if c.adult['light']:
        found |= {'Space its seeds need': c.spacing, 'Seeds fly up to': c.seed_range}
    found['Neurons'] = len(c.nerves.neurons)
    for source, target, weight in c.nerves.wires:
        wire = f'Wire: {SOURCES[source]} → {TARGETS[target]}'
        found[wire] = found.get(wire, 0) + weight
    return found


def typical(creatures):
    """The one closest to the middle of its kind in every trait."""
    middle = {trait: statistics.median(c.adult[trait] for c in creatures) for trait in TRAITS}
    return min(creatures, key=lambda c: sum(abs(c.adult[t] - m) / (abs(m) + 0.1) for t, m in middle.items()))


def comparison(old, new, old_name, new_name, story, caption):
    """How `new` differs from `old`, as HTML: first what gave it another name, then all else."""
    def number(value):
        return f'{value:.2f}'.rstrip('0').rstrip('.').replace('-', '−') if value else '–'

    was, now = museum.meanings(old_name), museum.meanings(new_name)
    kinds = {'prefix': 'Body', 'organs': 'Parts', 'suffix': 'Kind'}
    named = ''.join(
        f'<li><b>{title}</b>: <i>{was[part][0]}</i> → <i>{now[part][0]}</i>'
        f'<div class="dim"><i>{was[part][0]}</i>: {was[part][1]}<br><i>{now[part][0]}</i>: {now[part][1]}</div></li>'
        for part, title in kinds.items() if was[part] != now[part])
    if not named and old_name != new_name:
        named = '<li><b>Breeding</b>: they have the same parts, but have grown too different to have young together, or hardly ever do</li>'
    before, after = makeup(old), makeup(new)
    rows = []
    for trait in dict.fromkeys([*before, *after]):
        a, b = before.get(trait, 0), after.get(trait, 0)
        if number(a) != number(b):
            gap = abs(b - a)
            if trait == 'Hue':
                gap = min(gap, 360 - gap)
            rows.append((gap / (360 if trait == 'Hue' else max(abs(a), abs(b))), trait, number(a), number(b)))
    rows.sort(key=lambda row: -row[0])
    same = len({*before, *after}) - len(rows)
    table = ''.join(f'<tr><td>{escape(trait)}</td><td>{a}</td><td>{b}</td></tr>' for _, trait, a, b in rows)
    return (f'<p>{story}</p><div class="pair"><figure>{svg(old.parts)}<figcaption><i>{old_name}</i><br>{caption}</figcaption></figure>'
            f'<figure>{svg(new.parts)}<figcaption><i>{new_name}</i><br>this one</figcaption></figure></div>'
            + (f'<h3>Why it has another name</h3><ul class="reasons">{named}</ul>' if named else '<p>They have the same name.</p>')
            + (f'<p>Looks: {looks(old.parts)} → {looks(new.parts)}. <span class="note">Looks vary within a species too.</span></p>'
               if looks(old.parts) != looks(new.parts) else '')
            + (f'<h3>Everything that differs</h3><table class="diff"><tr><th>Biggest change first</th><th>Other</th><th>This one</th></tr>{table}</table>'
               if rows else '<p>Nothing they were born with differs.</p>')
            + f'<p class="note">{same} other traits are the same.</p>')


def digits(values):
    return ''.join(str(min(9, int(v * 10))) for v in values)


class Simulation:
    """The one running world, shared by every open page."""

    def __init__(self, settings=None, saved=None):
        """Start a new world, or go on with the one `saved` under a name."""
        self.lock = threading.Lock()
        if saved:
            self._begin(saves.load(saved), saves.run_of(saved))
        else:
            self._begin(World(settings=settings or Settings.make()), saves.new_run())

    def _begin(self, world, run):
        self.world, self.run = world, run
        self.saved_at = self.kept_at = world.tick
        self.shown = {}     # creature id -> (how far it is grazed, the tick when that was first noticed)
        self.epoch = secrets.token_hex(4)   # tells pages that this is another world, where ids start afresh

    def _save(self):
        """Keep this run's fossils on disk, if it has any."""
        self.saved_at = self.world.tick
        if self.world.museum.fossils:
            museum.save(self.run, museum.record(self.world))

    def _keep(self):
        """Keep the run and the world itself, to go on with later."""
        if self.world.tick >= WORTH_KEEPING:
            self._save()
            self.kept_at = self.world.tick
            saves.save(self.run, self.world)

    def _tree(self):
        return self.world.museum.tree(self.world.creatures, self.world.tick)

    def close(self):
        with self.lock:
            self._keep()

    def reset(self, settings=None):
        """Leave this world, which is kept, for a new one."""
        with self.lock:
            world = World(settings=settings or Settings.make())
            self._keep()
            self._begin(world, saves.new_run())

    def load(self, name):
        """Leave this world, which is kept, for a saved one."""
        with self.lock:
            if name == self.run:
                raise ValueError('that is the world you are in')
            world = saves.load(name)    # before anything else, in case it can't be read
            self._keep()
            self._begin(world, saves.run_of(name))

    def save(self):
        """Save the world as it is now, where going on won't overwrite it."""
        with self.lock:
            self._save()
            name = saves.by_hand(self.run, self.world)
            saves.save(name, self.world)
            return {'name': name, 'tick': self.world.tick}

    def options(self):
        """What the page needs to set up a new world or open a saved one."""
        with self.lock:
            run, settings = self.run, self.world.settings.as_dict()
        return {'form': form(), 'sizes': SIZES, 'lengths': LENGTHS, 'now': settings, 'saved': [s for s in saves.summaries() if s['name'] != run]}

    def tree(self, run, view=''):
        """One run's fossil tree, with the list of runs to choose from. `view` can be 'species'."""
        with self.lock:
            now = run in ('', self.run)
            tree = self._tree() if now else museum.load(run)
            tree.pop('truth', None)     # the page doesn't show it
            others = [name for name in museum.saved_runs() if name != self.run]
            current = self.run
        # Only the running world needs the lock, not this.
        tree = museum.add_tags(tree)
        tree = museum.by_species(tree) if view == 'species' else {**tree, 'nodes': chronicle.thin(tree['nodes'])}
        return {**tree, 'run': current if now else run, 'current': current, 'runs': [current, *others], 'words': museum.WORDS}

    def report(self, run, truth):
        """(run, everything about it as text) for reading or giving to an LLM."""
        with self.lock:
            now = run in ('', self.run)
            name, record = (self.run, museum.record(self.world)) if now else (run, museum.load(run))
        return name, chronicle.report(name, record, truth)

    def release(self, dna, count=RELEASED, varied=False):
        """Add copies of a creature. If `varied`, each has a few weak wires of its own, as the first cells of a world do."""
        if not 1 <= count <= MOST_RELEASED:
            raise ValueError(f'from 1 to {MOST_RELEASED} can be released at once')
        with self.lock:
            for _ in range(count):
                self.world.add(first_wires(dna, self.world.rng, FIRST_WIRES) if varied else dna)

    def keep(self, creature_id):
        """Put a living creature's DNA in the zoo."""
        with self.lock:
            c = next((c for c in self.world.creatures if c.id == creature_id), None)
            if c is None:
                raise ValueError('that creature has died')
            seed, tick = self.world.settings.seed, self.world.tick
            return zoo.keep(c.dna, museum.called(c), f'From the world with seed {seed} at tick {tick:,}, generation {c.generation:,}.')

    def step(self, ticks, since, epoch=None, patience=math.inf, seen=math.inf):
        """Run some ticks, or as many of them as fit in `patience` seconds, but at least one.

        Bodies are only sent for creatures the page hasn't seen or that were grazed or grew back after `seen`,
        the tick it last saw, or all if it last saw another world."""
        with self.lock:
            if epoch is not None and epoch != self.epoch:
                ticks = since = 0
            started = time.monotonic()
            for _ in range(ticks):
                self.world.step()
                if time.monotonic() - started >= patience:
                    break
            if self.world.tick - self.saved_at >= SAVE_EVERY:
                self._save()
            if self.world.tick - self.kept_at >= KEEP_EVERY:
                self._keep()
            alive = self.world.creatures
            shown, self.shown = self.shown, {}
            for c in alive:
                before, now = shown.get(c.id, (0, 0)), grazed(c)
                self.shown[c.id] = before if before[0] == now else (now, self.world.tick)
            return {
                'tick': self.world.tick,
                'epoch': self.epoch,
                'seed': self.world.settings.seed,
                'seasons': self.world.settings.seasons,
                'year': self.world.tick % YEAR_EVERY / YEAR_EVERY,
                'daylight': round(self.world.daylight, 2),
                'newest': max((c.id for c in alive), default=since),
                'creatures': [[c.id, round(c.x, 1), round(c.y, 1), round(c.facing), round(c.scale, 2)] for c in alive],
                'bodies': [{'id': c.id, 'svg': svg(c.parts, self.shown[c.id][0]), 'side': round(frame(c.parts)[2] * SCALE, 1)}
                           for c in alive if c.id > since or self.shown[c.id][1] > seen],
                'remains': [[round(r.x), round(r.y), round(r.radius * r.health / r.vitals['health'], 1), round(r.vitals['woody'], 1)]
                            for r in self.world.remains if r.alive],
                'history': self.world.history,
                # One digit per tile, to keep a message sent many times a second small.
                'moisture': digits(self.world.terrain.moisture),
                'fertility': digits(self.world.terrain.fertility),
                'broth': digits(b / MOST_BROTH for b in self.world.terrain.broth),
                'ways': [title.capitalize() + 's' for title in WAYS.values()],
                'storms': [[round(x), round(y), round(radius)] for x, y, radius, _ in self.world.terrain.storms],
                'blooms': [[round(b[0]), round(b[1]), round(b[2]), round(self.world.terrain.bloom_strength(b), 2)]
                           for b in self.world.terrain.blooms],
                'pools': [[round(p[0]), round(p[1]), round(p[2])] for p in self.world.terrain.pools],
                'fossils': len(self.world.museum.fossils),
                'origins': self.world.origins,
                'start': self.world.settings.start,
                'arrivals': self.world.arrivals[-3:],
                'light_found': self.world.light_found,
                'sea': round(self.world.terrain.sea, 3),
            }

    def ground(self):
        with self.lock:
            t = self.world.terrain
            middles = [((i % t.columns + 0.5) * TILE, (i // t.columns + 0.5) * TILE) for i in range(t.columns * t.rows)]
            flows = [(x, y, t.current(x, y)) for x, y in middles]
            return {'ground': self.epoch, 'water': t.water, 'heights': [round(v, 3) for v in t.height],
                    'width': t.wide, 'height': t.high, 'columns': t.columns, 'rows': t.rows, 'wraps': t.wraps,
                    'rock': [int(v) for v in t.rock],
                    # How fast the water goes in each tile, and streaks to show it: where one is, and which way that goes.
                    'paces': [round(math.hypot(*flow), 3) for _, _, flow in flows],
                    'currents': [[round(x), round(y), *(round(v, 2) for v in flow)] for i, (x, y, flow) in enumerate(flows)
                                 if (i % t.columns + i // t.columns) % 2 == 0 and math.hypot(*flow) > CURRENT / 10],
                    'rainfall': [round(v, 2) for v in t.rainfall]}

    def health(self):
        with self.lock:
            return health.checkup(self.world)

    def species(self):
        """The living species of each of WAYS, then of everything in water, as [name, ids], most common first.

        A species is a name the museum would give, so these match the names of fossils.
        """
        with self.lock:
            depth, tile = self.world.terrain.depth, self.world.terrain.tile
            groups = {way: defaultdict(list) for way in (*WAYS, 'in water')}
            for c in self.world.creatures:
                name = museum.called(c)
                groups[c.role][name].append(c.id)
                if depth[tile(c.x, c.y)] > 0.3:     # as World counts them
                    groups['in water'][name].append(c.id)
        return [sorted(found.items(), key=lambda item: (-len(item[1]), item[0])) for found in groups.values()]

    def compare(self, creature_id, species=''):
        """A living creature beside a typical one of another living species, or, with no species
        given, beside the last of its line before it was its own species."""
        with self.lock:
            c = next((c for c in self.world.creatures if c.id == creature_id), None)
            if c is None:
                return {'html': '<p>That creature has died, so it can’t be compared.</p>'}
            label, kind = museum.called(c), c.line.species
            if species:
                others = [o for o in self.world.creatures if o is not c and museum.called(o) == species]
                if not others:
                    return {'html': '<p>None of that species are alive now.</p>'}
                old, old_name = typical(others), species
                story = f'Beside a typical living <i>{old_name}</i>.'
                caption = 'typical'
            elif kind.parent:
                old, old_name, caption = Creature(kind.before), kind.parent.name, 'its last ancestor'
                since = c.generation - kind.generation
                story = (f'It came from <i>{old_name}</i>. The first <i>{label}</i> in its line was born at tick {kind.born:,}, '
                         + ('and is this very creature.' if c.line.born == kind.born and not since else
                            f'{since} generation{"" if since == 1 else "s"} before this one.' if since else 'like this one.'))
            else:
                return {'html': '<p>This is one of the first kinds of life here, so it didn’t come from another species. '
                                'Pick a living species above to compare it with.</p>'}
            return {'html': comparison(old, c, old_name, label, story, caption)}

    def inspect(self, creature_id):
        with self.lock:
            c = next((c for c in self.world.creatures if c.id == creature_id), None)
            if c is None:
                return {'alive': False, 'html': '<span class="dim">That creature has died.</span>'}
            effect = ('hides it, best when still' if c.camouflaged else
                      'confuses hunters in a crowd, stands out alone' if c.dazzles else '')
            facts = [('Variety', f'<i>{museum.variety(c.hue)[0]}</i>'), ('Looks', looks(c.parts)), *([('Its marking', effect)] if effect else []), ('Generation', c.generation), ('Age', f'{c.age} (can live about {c.longevity:.0f})'), ('Children', c.children),
                     ('Energy', f'{c.energy:.0f} (cost {c.build_cost:.0f} to grow)'),
                     ('Health', f'{100 * c.health / c.vitals["health"]:.0f}%'),
                     ('Mutation rate', f'{mutability(c.dna):.2f}×')]
            if {'filter', 'mouth'} <= {part.kind for part in c.parts}:
                facts.append(('Its filter', 'crowded by its jaws, so it catches less broth'))
            if c.vitals['leafage'] and c.lost:
                facts.append(('Leaves left', f'{100 * c.foliage:.0f}%, after grazing'))
            if not c.grown:
                facts.append(('Growing', f'{100 * c.size:.0f}% of its full weight'))
            if c.parentage:
                facts.append(('Parents', 'two' if len(c.parentage) > 1 else 'one, which it copies'))
            if c.dormant:
                facts.append(('Dormant', 'waiting for better times'))
            if self.world.origins:
                facts.append(('Ancestors with leaves', 'yes' if c.leafy_line else 'never'))
            earned = sum(c.eaten.values())
            if earned:
                facts.append(('Lives on', ', '.join(f'{100 * v / earned:.0f}% {k}' for k, v in c.eaten.items() if v)))
            if c.worn:
                facts.append(('Ground worn out by its kind', f'{100 * c.worn:.0f}% more upkeep'))
            if c.fed > 0.01:
                facts.append(('Fertilizer from prey', f'{c.fed:.1f}'))
            if c.lives_on_light:
                facts += [('Water', f'{100 * c.water / c.vitals["tank"]:.0f}%'),
                          ('Space its seeds need', f'{c.spacing:.0f}'), ('Seeds fly up to', f'{c.seed_range:.0f}')]
            else:
                facts.append(('Young to care for', len(c.young)))
            facts += [(name.replace('_', ' ').capitalize(), f'{c.vitals[name]:.1f}')
                      for name in TRAITS if c.vitals[name]]
            rows = ''.join(f'<tr><td>{k}</td><td>{v}</td></tr>' for k, v in facts)
            return {'alive': True, 'kept': zoo.has(c.dna), 'name': museum.called(c),
                    'html': f'{svg(c.parts, grazed(c))}<h2>{WAYS[c.role].capitalize()}</h2>'
                            f'<div class="dim">{len(split(c.dna))} genes: {describe(body_plan(c.parts))}</div>'
                            f'<table>{rows}</table>{wiring(c.dna, self.world.origins)}<a href="/?dna={encode(c.dna)}">Open in breeder</a>'}


class Handler(BaseHTTPRequestHandler):
    simulation = None

    def do_GET(self):
        url, query = self._parse()
        try:
            dna = decode(query['dna']) if 'dna' in query else ANCESTOR
            if url.path == '/':
                self._send(200, breed_page(dna))
            elif url.path == '/drift':
                self._send(200, drift_page(dna))
            elif url.path == '/random':
                self._redirect(f'/?dna={encode(random_dna())}')
            elif url.path == '/zoo':
                self._send(200, exhibit_page(query['id']) if 'id' in query else zoo_page())
            elif url.path == '/world':
                self._send_file('world.html')
            elif url.path == '/museum':
                self._send_file('museum.html')
            elif url.path == '/health':
                self._send_file('health.html')
            elif url.path == '/world/health':
                self._send_json(self.simulation.health())
            elif url.path == '/museum/tree':
                self._send_json(self.simulation.tree(query.get('run', ''), query.get('view', '')))
            elif url.path == '/museum/report':
                truth = query.get('truth') != '0'
                run, text = self.simulation.report(query.get('run', ''), truth)
                self._send(200, text, 'text/markdown; charset=utf-8',
                           f'evolution-{run}{"" if truth else "-fossils"}.md')
            elif url.path == '/d3.min.js':
                self._send_file('d3.min.js', 'text/javascript; charset=utf-8')
            elif url.path in STATIC:
                self._send_file(STATIC[url.path], TYPES[STATIC[url.path].suffix])
            elif url.path == '/world/options':
                self._send_json(self.simulation.options())
            elif url.path == '/world/ground':
                self._send_json(self.simulation.ground())
            elif url.path == '/world/species':
                self._send_json(self.simulation.species())
            elif url.path == '/world/compare':
                self._send_json(self.simulation.compare(int(query.get('id', 0)), query.get('with', '')))
            elif url.path == '/world/creature':
                self._send_json(self.simulation.inspect(int(query.get('id', 0))))
            else:
                self._send(404, page('Page not found', [('Start over', '/')], ''))
        except ValueError as error:
            self._bad_request(error)

    def do_POST(self):
        url, query = self._parse()
        # Other websites can make a browser post here; only accept our own pages.
        origin = self.headers.get('Origin')
        if origin and urlparse(origin).netloc != self.headers.get('Host'):
            return self._send(403, 'Forbidden')
        try:
            if url.path == '/world/step':
                ticks = min(max(int(query.get('ticks', 1)), 0), MAX_TICKS)
                self._send_json(self.simulation.step(ticks, int(query.get('since', 0)), query.get('epoch'), PATIENCE, float(query.get('seen', 'inf'))))
            elif url.path == '/world/reset':
                self.simulation.reset(Settings.make(query))
                self._send_json({})
            elif url.path == '/world/save':
                self._send_json(self.simulation.save())
            elif url.path == '/world/load':
                self.simulation.load(query.get('name', ''))
                self._send_json({})
            elif url.path == '/world/release':
                self.simulation.release(with_instinct(decode(query.get('dna', ''))))
                self._redirect('/world', 303)
            elif url.path == '/world/keep':
                self._send_json({'key': self.simulation.keep(int(query.get('id', 0)))})
            elif url.path == '/zoo/keep':
                dna = decode(query.get('dna', ''))
                self._redirect(f'/zoo?id={zoo.keep(dna, museum.name(Creature(dna)), "From the breeder.")}', 303)
            elif url.path == '/zoo/release':
                key = query.get('id', '')
                self.simulation.release(zoo.read(key)['dna'], int(self._form().get('count', RELEASED)), key == 'first-cell')
                self._redirect('/world', 303)
            elif url.path == '/zoo/rename':
                zoo.rename(query.get('id', ''), self._form().get('name', ''))
                self._redirect(f'/zoo?id={query["id"]}', 303)
            elif url.path == '/zoo/remove':
                zoo.remove(query.get('id', ''))
                self._redirect('/zoo', 303)
            else:
                self._send(404, 'Not found')
        except ValueError as error:
            self._bad_request(error)

    def _parse(self):
        url = urlparse(self.path)
        return url, {key: values[0] for key, values in parse_qs(url.query, keep_blank_values=True).items()}

    def _form(self):
        """The fields of a form that was sent."""
        length = int(self.headers.get('Content-Length') or 0)
        if not 0 <= length <= MAX_FORM:
            raise ValueError('that is too much to read')
        text = self.rfile.read(length).decode('utf-8', 'replace')
        return {key: values[0] for key, values in parse_qs(text, keep_blank_values=True).items()}

    def _bad_request(self, error):
        self._send(400, page('Can’t read that request', [('Start over', '/')], escape(str(error))))

    def _redirect(self, address, status=302):
        self.send_response(status)
        self.send_header('Location', address)
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Content-Length', '0')
        self.end_headers()

    def _send_file(self, name, kind='text/html; charset=utf-8'):
        self._send(200, (Path(__file__).parent / name).read_bytes(), kind)

    def _send_json(self, value):
        self._send(200, json.dumps(value), 'application/json')

    def _send(self, status, content, kind='text/html; charset=utf-8', download=None):
        data = content if isinstance(content, bytes) else content.encode()
        self.send_response(status)
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(data)))
        if download:
            self.send_header('Content-Disposition', f'attachment; filename="{download}"')
        try:
            self.end_headers()
            self.wfile.write(data)
        except ConnectionError:
            pass    # the page was closed before the answer arrived

    def log_message(self, *args):
        pass


def listen(port):
    """A server on this port, or on the next one that is free."""
    for number in range(port, min(port + PORTS, 65536)):
        try:
            return ThreadingHTTPServer(('127.0.0.1', number), Handler)
        except OSError as error:
            if error.errno != errno.EADDRINUSE:
                raise
    raise SystemExit(f'Ports {port} to {number} are all in use. Pick another with --port.')


def main():
    parser = argparse.ArgumentParser(description='Watch creatures evolve, or breed them by eye.')
    parser.add_argument('--port', type=int, default=8017, help='the next free one is used if this is taken')
    parser.add_argument('--seed', type=int, help='the same seed always gives the same world')
    parser.add_argument('--load', metavar='WORLD', help="go on with a saved world: a name from the worlds folder, or 'latest'")
    parser.add_argument('--blank', action='store_true', help='start with nothing alive, to release creatures into')
    parser.add_argument('--classic', action='store_true', help='start with ready-made plants and animals')
    parser.add_argument('--no-open', action='store_true', help="don't open a browser")
    args = parser.parse_args()
    if not 0 <= args.port <= 65535:
        parser.error('a port is a number from 0 to 65535')
    if args.blank and args.classic:
        parser.error('a world is either blank or classic')
    if args.load and (args.blank or args.classic or args.seed is not None):
        parser.error('a loaded world keeps its own seed and settings')
    server = listen(args.port)
    try:
        name = (saves.saved() or [''])[0] if args.load == 'latest' else args.load
        if args.load and not name:
            parser.error('no worlds have been saved yet')
        Handler.simulation = Simulation(Settings.make({'seed': args.seed, 'start': 'blank' if args.blank else 'classic' if args.classic else 'origins'}), name)
    except ValueError as error:
        parser.error(str(error))
    if server.server_port != args.port and args.port:
        print(f'Port {args.port} is in use, so this one is on {server.server_port}.')
    address = f'http://127.0.0.1:{server.server_port}/world'
    print(f'Running at {address} with seed {Handler.simulation.world.settings.seed} (Ctrl+C to stop)', flush=True)
    if not args.no_open:
        webbrowser.open(address)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        Handler.simulation.close()
        if Handler.simulation.world.tick >= WORTH_KEEPING:
            print('Saved. Go on with it by adding --load latest')


if __name__ == '__main__':
    main()
