"""Pictures of bodies as SVG, and DNA as text short enough for a web address."""
import math

from body import marking_of, secretion
from creatures import bounds
from genome import GENE_SIZE, MAX_GENES

DRAW_ORDER = ('flagellum', 'root', 'wood', 'leaf', 'fin', 'claw', 'limb', 'spike', 'trunk', 'scales', 'gland', 'gill', 'armor',
              'antenna', 'whisker', 'ear', 'filter', 'mouth', 'eye')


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
