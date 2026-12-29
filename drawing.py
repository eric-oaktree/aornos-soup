"""Pictures of bodies as SVG, and DNA as text short enough for a web address."""
import math
import zlib

from body import marking_of, secretion
from creatures import bounds
from genome import GENE_SIZE, MAX_GENES, OLD_SIZE, modern

DRAW_ORDER = ('flagellum', 'threads', 'root', 'holdfast', 'wood', 'leaf', 'fin', 'claw', 'limb', 'spike', 'fruit', 'trunk', 'scales', 'gland', 'gill', 'armor',
              'tentacle', 'antenna', 'whisker', 'ear', 'filter', 'mouth', 'eye')


GLANDS = {'lure': '#e58fb0', 'mask': '#9aa3ad', 'antidote': '#f2f2ea', 'poison': '#b8d432', 'bitters': '#e0a53a', 'stink': '#7a5a3a'}
SHADES = ('red to orange', 'yellow', 'green', 'blue-green', 'blue', 'indigo', 'purple', 'pink')

def looks(parts):
    """The color and markings of a body in words. They vary within a species."""
    marking = marking_of(parts[0].marking)
    return SHADES[int(parts[0].hue * len(SHADES))] + (f', with {marking}' if marking else '')


def _paint(part):
    """The markings on a root trunk, which always lies flat."""
    marking = marking_of(part.marking)
    if not marking:
        return ''
    x, y, length, width = part.x, part.y, part.length, part.width
    # The second color drifts along with the value, so markings vary in color too.
    hue = (part.hue + 2 * part.marking) % 1 * 360
    light, dark = f'hsl({hue:.0f} 65% 80%)', f'hsl({hue:.0f} 50% 28%)'
    if marking == 'a stripe':
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{x + length:.1f}" y2="{y:.1f}" stroke="{light}" '
                f'stroke-width="{width * .3:.1f}" stroke-linecap="round"/>')
    if marking == 'a dark tail end':
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{x + length * .12:.1f}" y2="{y:.1f}" stroke="{dark}" '
                f'stroke-width="{width:.1f}" stroke-linecap="round"/>')
    if marking == 'bands':
        n = max(2, round(length / (width * .6)))
        return ''.join(f'<line x1="{x + length * (i + .5) / n:.1f}" y1="{y - width / 2:.1f}" x2="{x + length * (i + .5) / n:.1f}" '
                       f'y2="{y + width / 2:.1f}" stroke="{dark}" stroke-width="{length / n * .4:.1f}"/>' for i in range(n))
    size, gap, color = (.17, .5, dark) if marking == 'spots' else (.07, .2, light)
    n = max(2, round(length / (width * gap)))
    return ''.join(f'<circle cx="{x + length * (i + .5) / n:.1f}" cy="{y + width * (.2, -.22, .02, -.3, .3)[i % (2 if marking == "spots" else 5)]:.1f}" '
                   f'r="{width * size:.1f}" fill="{color}"/>' for i in range(n))


def encode(dna):
    # Three digits per value, no separators, keeps the address short. The letter tells it from those of before the map of parts.
    return 'm' + ''.join(f'{min(int(v * 1000), 999):03d}' for v in dna)


def decode(text):
    """Read DNA from an address. Raises ValueError if it isn't valid."""
    digits, size = text.removeprefix('m'), 3 * (GENE_SIZE if text.startswith('m') else OLD_SIZE)
    if not digits or len(digits) % size or len(digits) > size * MAX_GENES or not (digits.isascii() and digits.isdigit()):
        raise ValueError('that is not valid creature DNA')
    dna = [int(digits[i:i + 3]) / 1000 for i in range(0, len(digits), 3)]
    return dna if text.startswith('m') else modern(dna)


def _shape(part):
    x, y = part.x, part.y
    tx, ty = part.tip
    fill = f'hsl({part.hue * 360:.0f} 45% 55%)'
    dark = f'hsl({part.hue * 360:.0f} 45% 32%)'
    if part.kind in ('trunk', 'limb'):
        line = f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke-linecap="round"'
        return (f'{line} stroke="{dark}" stroke-width="{part.width + 1.6:.1f}"/>'
                f'{line} stroke="{fill}" stroke-width="{part.width:.1f}"/>' + _paint(part))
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
    if part.kind == 'filter':
        # A comb of fine bristles, spread like a fan.
        return ''.join(f'<line x1="{x + s * nx * .5:.1f}" y1="{y + s * ny * .5:.1f}" x2="{tx + s * nx * 1.6:.1f}" y2="{ty + s * ny * 1.6:.1f}" '
                       f'stroke="#e8c06a" stroke-width=".9" stroke-linecap="round"/>' for s in (-1, -.5, 0, .5, 1))
    if part.kind == 'eye':
        # Drawn in its real shape, with the iris in the color it sees best.
        r, turn = part.width / 2, math.degrees(part.angle)
        px, py = x + math.cos(part.angle) * r * .35, y + math.sin(part.angle) * r * .35
        return (f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{part.length / 2:.1f}" ry="{r:.1f}" '
                f'transform="rotate({turn:.0f} {x:.1f} {y:.1f})" fill="#fff" stroke="#222" stroke-width=".7"/>'
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * .62:.1f}" fill="{fill}"/>'
                f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * .32:.1f}" fill="#111"/>')
    if part.kind == 'fin':
        # A fan, widest at the far edge.
        return (f'<path d="M{x:.1f} {y:.1f}L{tx + nx * 2:.1f} {ty + ny * 2:.1f}Q{x * -.15 + tx * 1.15:.1f} '
                f'{y * -.15 + ty * 1.15:.1f} {tx - nx * 2:.1f} {ty - ny * 2:.1f}Z" fill="{fill}" stroke="{dark}" '
                f'fill-opacity=".8"/>')
    if part.kind == 'claw':
        return (f'<path d="M{x + nx:.1f} {y + ny:.1f}Q{tx + nx * 2:.1f} {ty + ny * 2:.1f} {tx - nx * 2:.1f} '
                f'{ty - ny * 2:.1f}Q{tx:.1f} {ty:.1f} {x - nx:.1f} {y - ny:.1f}Z" fill="#3b3733"/>')
    if part.kind == 'gill':
        # Three slits across the body.
        return ''.join(
            f'<line x1="{gx + nx:.1f}" y1="{gy + ny:.1f}" x2="{gx - nx:.1f}" y2="{gy - ny:.1f}" '
            f'stroke="#d0485f" stroke-width="1.6" stroke-linecap="round"/>'
            for gx, gy in (part.along(t) for t in (0, 0.3, 0.6)))
    if part.kind == 'root':
        mx, my = part.along(0.5)
        return (f'<path d="M{x:.1f} {y:.1f}Q{mx + nx * 3:.1f} {my + ny * 3:.1f} {tx:.1f} {ty:.1f}" fill="none" '
                f'stroke="#8a6844" stroke-width="{part.width * .6:.1f}" stroke-linecap="round"/>')
    if part.kind == 'flagellum':
        # A whip, waving from side to side.
        dx, dy = tx - x, ty - y
        wave = ''.join(f'Q{x + dx * (t - .125) + s * nx * 6:.1f} {y + dy * (t - .125) + s * ny * 6:.1f} '
                       f'{x + dx * t:.1f} {y + dy * t:.1f}' for t, s in ((.25, 1), (.5, -1), (.75, 1), (1, -1)))
        return f'<path d="M{x:.1f} {y:.1f}{wave}" fill="none" stroke="{dark}" stroke-width="1.3" stroke-linecap="round"/>'
    if part.kind == 'wood':
        # A log with its grain showing.
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke="#5b4028" stroke-width="{part.width:.1f}"/>'
                f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke="#94704a" '
                f'stroke-width="{part.width * .35:.1f}" stroke-dasharray="7 2"/>')
    if part.kind == 'scales':
        # Overlapping plates along the body.
        r = part.width / 2
        return ''.join(f'<circle cx="{sx:.1f}" cy="{sy:.1f}" r="{r:.1f}" fill="{fill}" stroke="{dark}" stroke-width=".8"/>'
                       for sx, sy in (part.along(t) for t in (0.8, 0.55, 0.3, 0.05)))
    if part.kind == 'gland':
        cx, cy = part.along(0.5)
        return (f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{(part.length + part.width) / 4:.1f}" fill="{GLANDS[secretion(part.hue)]}" '
                f'stroke="#5a6a10"/><circle cx="{cx:.1f}" cy="{cy:.1f}" r="1.3" fill="#5a6a10"/>')
    if part.kind == 'ear':
        # A cup, open at the far end.
        cx, cy = part.along(0.6)
        return (f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{part.length * .6:.1f}" ry="{part.width * .5:.1f}" fill="{fill}" stroke="{dark}" '
                f'transform="rotate({math.degrees(part.angle):.0f} {cx:.1f} {cy:.1f})"/>'
                f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{part.length * .35:.1f}" ry="{part.width * .25:.1f}" fill="#f3c6bd" '
                f'transform="rotate({math.degrees(part.angle):.0f} {cx:.1f} {cy:.1f})"/>')
    if part.kind == 'whisker':
        # A fine hair, bent by the flow.
        return (f'<path d="M{x:.1f} {y:.1f}Q{(x + tx) / 2 - ny * 4:.1f} {(y + ty) / 2 + nx * 4:.1f} {tx:.1f} {ty:.1f}" fill="none" '
                f'stroke="#d9d2c0" stroke-width=".7" stroke-linecap="round"/>')
    if part.kind == 'threads':
        # A fine web that forks as it goes.
        lines = [((x, y), (tx, ty))]
        for t, s in ((.25, 1), (.45, -1), (.65, 1)):
            fx, fy = part.along(t)
            reach = part.length * .4
            bend = part.angle + s * .6
            lines.append(((fx, fy), (fx + math.cos(bend) * reach, fy + math.sin(bend) * reach)))
        return ''.join(f'<line x1="{a:.1f}" y1="{b:.1f}" x2="{c:.1f}" y2="{d:.1f}" stroke="#cfc3a6" stroke-width="{max(.6, part.width * .5):.1f}" '
                       f'stroke-linecap="round"/>' for (a, b), (c, d) in lines)
    if part.kind == 'fruit':
        # Round and bright, on a short stalk.
        cx, cy, r = *part.along(0.6), (part.length + part.width) / 4
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{cx:.1f}" y2="{cy:.1f}" stroke="#5b7a33" stroke-width="1.2"/>'
                f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r:.1f}" fill="hsl({part.hue * 360:.0f} 75% 55%)" stroke="{dark}" stroke-width=".8"/>'
                f'<circle cx="{cx - r * .3:.1f}" cy="{cy - r * .3:.1f}" r="{r * .22:.1f}" fill="#fff" fill-opacity=".7"/>')
    if part.kind == 'holdfast':
        # A stalk that ends in a sucker.
        return (f'<line x1="{x:.1f}" y1="{y:.1f}" x2="{tx:.1f}" y2="{ty:.1f}" stroke="#8c7a5e" stroke-width="{part.width * .4:.1f}"/>'
                f'<line x1="{tx + nx:.1f}" y1="{ty + ny:.1f}" x2="{tx - nx:.1f}" y2="{ty - ny:.1f}" stroke="#6b5b43" '
                f'stroke-width="{max(1.0, part.length * .25):.1f}" stroke-linecap="round"/>')
    if part.kind == 'tentacle':
        # A trailing arm, curled at the end and beaded with stings.
        mx, my = part.along(0.6)
        return (f'<path d="M{x:.1f} {y:.1f}Q{mx + nx * 5:.1f} {my + ny * 5:.1f} {tx:.1f} {ty:.1f}" fill="none" '
                f'stroke="{fill}" stroke-width="{max(1.0, part.width * .6):.1f}" stroke-linecap="round"/>'
                f'<path d="M{x:.1f} {y:.1f}Q{mx + nx * 5:.1f} {my + ny * 5:.1f} {tx:.1f} {ty:.1f}" fill="none" '
                f'stroke="#f0c8dc" stroke-width="1" stroke-linecap="round" stroke-dasharray="0 3.5"/>')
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


# How far a plant has been eaten down: 0 for whole, then this many steps of losing its leaves, then as many of losing its stem.
GRAZED_STEPS = 3


def grazed(creature):
    """How far a plant has been eaten down, in the steps that it is drawn in."""
    leafage = creature.vitals['leafage']
    if not leafage or not creature.lost:
        return 0
    if creature.lost < leafage:
        return math.ceil(creature.lost / leafage * GRAZED_STEPS)
    return GRAZED_STEPS + min(GRAZED_STEPS, math.ceil((creature.lost - leafage) / (1 - leafage) * GRAZED_STEPS))


def _bitten_leaf(part, left):
    """A leaf with only the share `left` of its length, a ragged edge, and its midrib showing."""
    fill, dark = f'hsl({part.hue * 360:.0f} 45% 55%)', f'hsl({part.hue * 360:.0f} 45% 32%)'
    x, y, (tx, ty) = part.x, part.y, part.tip
    ux, uy = math.cos(part.angle), math.sin(part.angle)
    nx, ny = -uy * part.width / 2, ux * part.width / 2
    # Each side of a whole leaf is a curve from its base to its tip. This is the first part of both.
    along = part.length * (.9 * left * (1 - left) + left * left)
    wide = 4 * left * (1 - left)
    bx, by = part.length * .45 * left, 2 * left
    def at(forward, across):
        return f'{x + ux * forward + nx * across:.1f} {y + uy * forward + ny * across:.1f}'
    tooth = part.length * .09
    edge = ''.join(f'L{at(along + (tooth if i % 2 else -tooth), wide * (1 - i / 2.5))}' for i in range(1, 5))
    rib = part.length * (.5 + .4 * left)
    return (f'<path d="M{x:.1f} {y:.1f}L{at(rib, 0)}" fill="none" stroke="{dark}" stroke-width="1.2" stroke-linecap="round"/>'
            f'<path d="M{x:.1f} {y:.1f}Q{at(bx, by)} {at(along, wide)}{edge}L{at(along, -wide)}Q{at(bx, -by)} {x:.1f} {y:.1f}Z" fill="{fill}" stroke="{dark}"/>')


def _bite_out(shapes, trunk, count):
    """The drawing with bites taken out of both sides of its stem, and the pale flesh showing at their edges."""
    ux, uy, r = math.cos(trunk.angle), math.sin(trunk.angle), trunk.width * .34
    spots = []
    for i in range(count):
        forward, side = trunk.length * (.08 + .84 * (i * .38 % 1)), trunk.width * (.52 if i % 2 else -.52)
        spots.append((trunk.x + ux * forward - uy * side, trunk.y + uy * forward + ux * side))
    def circles(radius, color):
        return ''.join(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{radius:.1f}" fill="{color}"/>' for x, y in spots)
    # Pictures on one page share their names, so each kind of cut needs its own.
    name = f'{zlib.crc32(repr((spots, r)).encode()):x}'
    half = trunk.width / 2
    return (f'<defs><mask id="m{name}" maskUnits="userSpaceOnUse" x="-999" y="-999" width="1998" height="1998">'
            f'<rect x="-999" y="-999" width="1998" height="1998" fill="#fff"/>{circles(r, "#000")}</mask>'
            f'<clipPath id="c{name}"><rect x="{trunk.x - half:.1f}" y="{trunk.y - half:.1f}" width="{trunk.length + trunk.width:.1f}" height="{trunk.width:.1f}" '
            f'rx="{half:.1f}" transform="rotate({math.degrees(trunk.angle):.1f} {trunk.x:.1f} {trunk.y:.1f})"/></clipPath></defs>'
            f'<g mask="url(#m{name})">{shapes}<g clip-path="url(#c{name})">{circles(r + trunk.width * .13, "#efe3bd")}</g></g>')


def svg(parts, eaten=0):
    """A picture of a body. `eaten` is how far it has been grazed, as `grazed` tells it."""
    left, top, side = frame(parts)
    leaves = 1 - min(eaten, GRAZED_STEPS) / GRAZED_STEPS * .75      # buds always stay
    shapes = ''.join(_bitten_leaf(p, leaves) if eaten and kind == 'leaf' else _shape(p)
                     for kind in DRAW_ORDER for p in parts if p.kind == kind)
    if eaten > GRAZED_STEPS:
        shapes = _bite_out(shapes, parts[0], 2 * (eaten - GRAZED_STEPS))
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" '
            f'viewBox="{left:.1f} {top:.1f} {side:.1f} {side:.1f}" aria-hidden="true">{shapes}</svg>')
