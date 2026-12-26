"""Watch creatures evolve, or breed them by eye.

    python3 viewer.py            open the world in a browser
    python3 viewer.py --port N   use another port

The world is at /world and the breeder is at /. The world only runs while a page
is open on it.

In the breeder, click an offspring to make it the next parent. The DNA is in the page address, so
the back button undoes a generation and a bookmark saves a creature.
"""
import argparse
import json
import math
import random
import threading
import webbrowser
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

from body import KINDS, body_plan, grow, stats
from brain import ACTIONS, NEURONS, SENSES, SOURCES, TARGETS, Brain
from creatures import ANCESTOR, SCALE, bounds, with_instinct
from genome import GENE_SIZE, MAX_GENES, mutate, random_dna, split
from world import World

LITTER = 15
RELEASED = 12       # copies added when a bred creature is released
MAX_TICKS = 100     # most ticks one request may run
DRIFT_STEPS = 24
DRAW_ORDER = ('leaf', 'limb', 'spike', 'trunk', 'armor', 'antenna', 'mouth', 'eye')

STYLE = """
:root { color-scheme: light dark; --bg:#f5f4ef; --card:#fff; --ink:#23241f; --dim:#6b6c64; --line:#dcdad0; --go:#2f6f4f }
@media (prefers-color-scheme: dark) {
  :root { --bg:#181a17; --card:#222520; --ink:#e9e8e0; --dim:#9d9f94; --line:#363a33; --go:#7cc29c } }
* { box-sizing:border-box }
body { margin:0; padding:20px; background:var(--bg); color:var(--ink); font:14px/1.45 system-ui,sans-serif }
header { display:flex; flex-wrap:wrap; gap:6px 18px; align-items:baseline; margin-bottom:16px }
h1 { font-size:18px; margin:0 } a { color:var(--go) }
main { display:grid; grid-template-columns:minmax(240px,320px) 1fr; gap:20px; align-items:start }
@media (max-width:760px) { main { grid-template-columns:1fr } }
.grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(150px,1fr)); gap:10px }
.card { display:block; background:var(--card); border:1px solid var(--line); border-radius:8px;
  padding:8px; color:inherit; text-decoration:none }
a.card:hover, a.card:focus-visible { border-color:var(--go); outline:1px solid var(--go) }
.card svg { display:block; width:100%; height:auto; aspect-ratio:1 }
button { font:inherit; margin-top:10px; padding:4px 10px }
.note { color:var(--dim); font-size:12px } .new { color:var(--go); font-weight:600 }
h3 { font-size:14px; margin:10px 0 2px }
.card svg.brain, #picked svg.brain { width:100%; height:auto; aspect-ratio:auto }
.brain text { font-size:10px; fill:var(--ink) }
.brain .neuron { fill:var(--card); stroke:var(--ink); stroke-width:1.5 }
.plus { stroke:#257de0; background:#257de0 } .minus { stroke:#f47230; background:#f47230 }
.key { display:inline-block; width:14px; height:3px; vertical-align:middle }
table { width:100%; border-collapse:collapse; margin-top:8px }
td { border-top:1px solid var(--line); padding:3px 0 } td:last-child { text-align:right; font-variant-numeric:tabular-nums }
"""


def encode(dna):
    # Three digits per value, no separators, keeps the address short.
    return ''.join(f'{min(int(v * 1000), 999):03d}' for v in dna)


def decode(text):
    """Read DNA from an address. Raises ValueError if it isn't valid."""
    longest = 3 * GENE_SIZE * MAX_GENES
    if not text or len(text) % (3 * GENE_SIZE) or len(text) > longest or not (text.isascii() and text.isdigit()):
        raise ValueError('that is not valid creature DNA')
    return [int(text[i:i + 3]) / 1000 for i in range(0, len(text), 3)]


def _shape(part):
    x, y = part.x, part.y
    tx, ty = part.tip
    fill = f'hsl({part.hue * 360:.0f} 45% 55%)'
    dark = f'hsl({part.hue * 360:.0f} 45% 32%)'
    if part.kind in ('trunk', 'limb'):
        line = f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke-linecap="round"'
        return (f'{line} stroke="{dark}" stroke-width="{part.width + 1.6:.1f}"/>'
                f'{line} stroke="{fill}" stroke-width="{part.width:.1f}"/>')
    # Unit vector across the part, for shapes with a base.
    nx, ny = -math.sin(part.angle) * part.width / 2, math.cos(part.angle) * part.width / 2
    if part.kind == 'spike':
        return (f'<path d="M{x + nx:.1f} {y + ny:.1f}L{tx:.1f} {ty:.1f}L{x - nx:.1f} {y - ny:.1f}Z" '
                f'fill="{dark}"/>')
    if part.kind == 'mouth':
        # Two jaws, open at the front.
        return ''.join(
            f'<path d="M{x:.1f} {y:.1f}L{x + s * nx * 1.6:.1f} {y + s * ny * 1.6:.1f}'
            f'L{tx + s * nx * .7:.1f} {ty + s * ny * .7:.1f}Z" fill="#c4473a" stroke="#6e1f18" stroke-width=".6"/>'
            for s in (1, -1))
    if part.kind == 'eye':
        # Drawn in its real shape, with the iris in the color it sees best.
        r, turn = part.width / 2, math.degrees(part.angle)
        px, py = x + math.cos(part.angle) * r * .35, y + math.sin(part.angle) * r * .35
        return (f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{part.length / 2:.1f}" ry="{r:.1f}" '
                f'transform="rotate({turn:.0f} {x:.1f} {y:.1f})" fill="#fff" stroke="#222" stroke-width=".7"/>'
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * .62:.1f}" fill="{fill}"/>'
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * .32:.1f}" fill="#111"/>')
    if part.kind == 'antenna':
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke="{dark}" stroke-width="1.2"/>'
                f'<circle cx="{tx:.1f}" cy="{ty:.1f}" r="{part.width * .7:.1f}" fill="{fill}" stroke="{dark}" stroke-width=".6"/>')
    if part.kind == 'leaf':
        mx, my = part.along(0.45)
        return (f'<path d="M{x:.1f} {y:.1f}Q{mx + nx * 2:.1f} {my + ny * 2:.1f} {tx:.1f} {ty:.1f}'
                f'Q{mx - nx * 2:.1f} {my - ny * 2:.1f} {x:.1f} {y:.1f}Z" fill="{fill}" stroke="{dark}"/>')
    # Armor: a plate lying across the direction it faces.
    ax, ay = -math.sin(part.angle) * part.length / 2, math.cos(part.angle) * part.length / 2
    return (f'<line x1="{x + ax:.1f}" y1="{y + ay:.1f}" x2="{x - ax:.1f}" y2="{y - ay:.1f}" '
            f'stroke="#777d85" stroke-width="{part.width:.1f}" stroke-linecap="round"/>')


def frame(parts):
    """The square a body is drawn in, as (left, top, side) in body units."""
    left, top, right, bottom = bounds(parts)
    # Small creatures aren't blown up to fill the frame, so size still shows.
    side = max(right - left, bottom - top, 70) + 32
    return (left + right - side) / 2, (top + bottom - side) / 2, side


def svg(parts):
    left, top, side = frame(parts)
    shapes = ''.join(_shape(p) for kind in DRAW_ORDER for p in parts if p.kind == kind)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" '
            f'viewBox="{left:.1f} {top:.1f} {side:.1f} {side:.1f}" aria-hidden="true">{shapes}</svg>')


def describe(plan):
    return ', '.join(f'{n} {kind}' for n, kind in zip(plan, KINDS) if n) or 'nothing'


def network(brain):
    """Draw the brain: senses in use on the left, neurons in the middle, actions on the right."""
    used = sorted({s for s, _, _ in brain.wires if s < len(SENSES)})
    slots = sorted(brain.neurons)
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
    for s, t, w in brain.wires:
        (x1, y1), (x2, y2) = start[s], end[t]
        look = f'class="{"plus" if w > 0 else "minus"}" stroke-width="{0.5 + abs(w) * 0.6:.1f}"'
        if s >= len(SENSES) and t - len(ACTIONS) == s - len(SENSES):
            shapes.append(f'<circle cx="{x1:.0f}" cy="{y1 - 8:.0f}" r="6" fill="none" {look}/>')
        else:
            shapes.append(f'<line x1="{x1:.0f}" y1="{y1:.0f}" x2="{x2:.0f}" y2="{y2:.0f}" {look}/>')
    for s in used:
        shapes.append(f'<text x="80" y="{start[s][1] + 3:.0f}" text-anchor="end">{SENSES[s]}</text>')
    for t, name in enumerate(ACTIONS):
        shapes.append(f'<text x="226" y="{end[t][1] + 3:.0f}">{name}</text>')
    for slot in slots:
        x, y = start[len(SENSES) + slot]
        bias, activation = brain.neurons[slot]
        shapes.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="5" class="neuron">'
                      f'<title>{NEURONS[slot]}: {activation}, bias {bias:+.1f}</title></circle>')
    return (f'<svg class="brain" viewBox="0 0 285 {height}" role="img" '
            f'aria-label="Brain wiring, listed in full below">{"".join(shapes)}</svg>')


def wiring(dna):
    """The brain as a picture, with every number in a list folded away underneath."""
    brain = Brain(dna)
    if not brain.wires:
        return '<h3>Brain</h3><div class="note">No wiring, so it never acts.</div>'
    lines = [f'{NEURONS[slot]}: {activation}, bias {bias:+.1f}'
             for slot, (bias, activation) in sorted(brain.neurons.items())]
    lines += [f'{SOURCES[s]} → {TARGETS[t]} {w:+.1f}'
              for s, t, w in sorted(brain.wires, key=lambda wire: -abs(wire[2]))]
    neurons = f'{len(brain.neurons)} neuron{"" if len(brain.neurons) == 1 else "s"}'
    return (f'<h3>Brain: {neurons}, {len(brain.wires)} wires</h3>{network(brain)}'
            f'<div class="note"><span class="key plus"></span> encourages '
            f'<span class="key minus"></span> discourages</div>'
            f'<details><summary>Every number</summary><div class="note">{"<br>".join(lines)}</div></details>')


def card(dna, previous_plan, title=''):
    parts = grow(dna)
    plan = body_plan(parts)
    change = '<span class="new">new body plan</span>' if plan != previous_plan else 'same body plan'
    return (f'<a class="card" href="/?dna={encode(dna)}">{svg(parts)}'
            f'<div>{title}{change}</div><div class="note">{describe(plan)}</div></a>')


def page(heading, links, content):
    nav = ' '.join(f'<a href="{href}">{label}</a>' for label, href in links)
    return (f'<!DOCTYPE html><html lang="en"><meta charset="utf-8"><title>Creature breeder</title>'
            f'<meta name="viewport" content="width=device-width"><style>{STYLE}</style>'
            f'<header><h1>{heading}</h1>{nav}</header>{content}</html>')


def _links(code):
    return [('New litter', f'/?dna={code}'), ('Drift from here', f'/drift?dna={code}'),
            ('Random creature', '/random'), ('Start over', '/'), ('World', '/world')]


def breed_page(dna, rng=random):
    parts = grow(dna)
    plan = body_plan(parts)
    rows = ''.join(f'<tr><td>{k.replace("_", " ")}</td><td>{v:.1f}</td></tr>' for k, v in stats(parts).items())
    litter = ''.join(card(mutate(dna, rng), plan) for _ in range(LITTER))
    return page('Pick the next parent', _links(encode(dna)),
                f'<main><div class="card">{svg(parts)}<strong>Parent</strong>'
                f'<div class="note">{len(split(dna))} genes: {describe(plan)}</div><table>{rows}</table>{wiring(dna)}'
                f'<form method="post" action="/world/release?dna={encode(dna)}">'
                f'<button>Release {RELEASED} into the world</button></form></div>'
                f'<div class="grid">{litter}</div></main>')


def drift_page(dna, rng=random):
    """One random child per generation, with nothing choosing between them."""
    code = encode(dna)
    cards = []
    plan = body_plan(grow(dna))
    for step in range(DRIFT_STEPS):
        if step:
            dna = mutate(dna, rng)
        cards.append(card(dna, plan, f'Gen {step}: '))
        plan = body_plan(grow(dna))
    links = [('Drift again', f'/drift?dna={code}'), ('Back to breeding', f'/?dna={code}')]
    return page(f'{DRIFT_STEPS - 1} generations of random drift', links, f'<div class="grid">{"".join(cards)}</div>')


class Simulation:
    """The one running world, shared by every open page."""

    def __init__(self):
        self.lock = threading.Lock()
        self.world = World()

    def reset(self):
        with self.lock:
            self.world = World()

    def release(self, dna):
        dna = with_instinct(dna)
        with self.lock:
            for _ in range(RELEASED):
                self.world.add(dna)

    def step(self, ticks, since):
        """Run some ticks. Bodies are only sent for creatures the page hasn't seen."""
        with self.lock:
            for _ in range(ticks):
                self.world.step()
            alive = self.world.creatures
            return {
                'tick': self.world.tick,
                'newest': max((c.id for c in alive), default=since),
                'creatures': [[c.id, round(c.x, 1), round(c.y, 1), round(c.facing)] for c in alive],
                'bodies': [{'id': c.id, 'svg': svg(c.parts), 'side': round(frame(c.parts)[2] * SCALE, 1)}
                           for c in alive if c.id > since],
                'history': self.world.history,
            }

    def inspect(self, creature_id):
        with self.lock:
            c = next((c for c in self.world.creatures if c.id == creature_id), None)
            if c is None:
                return {'html': '<span class="dim">That creature has died.</span>'}
            facts = [('Generation', c.generation), ('Age', c.age), ('Children', c.children),
                     ('Energy', f'{c.energy:.0f} (cost {c.build_cost:.0f} to grow)'),
                     ('Health', f'{100 * c.health / c.vitals["health"]:.0f}%')]
            facts += [(name.replace('_', ' ').capitalize(), f'{c.vitals[name]:.1f}')
                      for name in ('mass', 'speed', 'attack', 'bite', 'armor', 'light', 'vision_range', 'vision_angle', 'smell_range')]
            rows = ''.join(f'<tr><td>{k}</td><td>{v}</td></tr>' for k, v in facts)
            return {'html': f'{svg(c.parts)}<h2>{c.role.capitalize()}</h2>'
                            f'<div class="dim">{len(split(c.dna))} genes: {describe(body_plan(c.parts))}</div>'
                            f'<table>{rows}</table>{wiring(c.dna)}<a href="/?dna={encode(c.dna)}">Open in breeder</a>'}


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
            elif url.path == '/world':
                self._send(200, Path(__file__).with_name('world.html').read_text(encoding='utf-8'))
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
                self._send_json(self.simulation.step(ticks, int(query.get('since', 0))))
            elif url.path == '/world/reset':
                self.simulation.reset()
                self._send_json({})
            elif url.path == '/world/release':
                self.simulation.release(decode(query.get('dna', '')))
                self._redirect('/world', 303)
            else:
                self._send(404, 'Not found')
        except ValueError as error:
            self._bad_request(error)

    def _parse(self):
        url = urlparse(self.path)
        return url, {key: values[0] for key, values in parse_qs(url.query, keep_blank_values=True).items()}

    def _bad_request(self, error):
        self._send(400, page('Can’t read that request', [('Start over', '/')], escape(str(error))))

    def _redirect(self, address, status=302):
        self.send_response(status)
        self.send_header('Location', address)
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Content-Length', '0')
        self.end_headers()

    def _send_json(self, value):
        self._send(200, json.dumps(value), 'application/json')

    def _send(self, status, text, kind='text/html; charset=utf-8'):
        data = text.encode()
        self.send_response(status)
        self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


def main():
    parser = argparse.ArgumentParser(description='Watch creatures evolve, or breed them by eye.')
    parser.add_argument('--port', type=int, default=8017)
    parser.add_argument('--no-open', action='store_true', help="don't open a browser")
    args = parser.parse_args()
    Handler.simulation = Simulation()
    server = ThreadingHTTPServer(('127.0.0.1', args.port), Handler)
    address = f'http://127.0.0.1:{args.port}/world'
    print(f'Running at {address} (Ctrl+C to stop)')
    if not args.no_open:
        webbrowser.open(address)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == '__main__':
    main()
