"""The zoo: creatures kept to breed from, or to release into later worlds.

Each is a small JSON file in the `zoo` folder with its exact DNA, which is all it takes to grow it again.
"""
import hashlib
import json
import os
import re
import time
from pathlib import Path

from creatures import ANCESTOR, FISH, HUNTER, PLANT, SOAKER, WATER_PLANT
from genome import GENE_SIZE, MAX_GENES, OLD_SIZE, modern
from metabolism import metabolism

FOLDER = Path(__file__).with_name('zoo')
KEY = re.compile(r'[0-9a-f]{12}')
FORMAT = 2          # the first had DNA from before there was a map of parts, and doesn't say
LONGEST = 60        # letters in a name

# Always there, so that an empty world can be filled before anything has been kept: key -> (name, about, DNA).
STARTERS = {
    'first-cell': ('First cell', 'Lives on broth, in the sea. Worlds usually start from this.', SOAKER + metabolism()),
    'water-plant': ('Water plant', 'Lives on light, in the sea.', WATER_PLANT),
    'land-plant': ('Land plant', 'Lives on light, and has roots to drink with.', PLANT),
    'walker': ('Walking grazer', 'Eats plants on land.', ANCESTOR),
    'fish': ('Swimming grazer', 'Eats plants in the sea.', FISH),
    'hunter': ('Hunter', 'Eats animals on land.', HUNTER),
}


def _checked(dna, size=GENE_SIZE):
    """The same DNA, if it is any. Files can be edited or damaged."""
    if (not isinstance(dna, (list, tuple)) or not dna or len(dna) % size or len(dna) > size * MAX_GENES
            or not all(type(v) in (int, float) and 0 <= v <= 1 for v in dna)):
        raise ValueError('that is not valid creature DNA')
    return list(dna)


def key_of(dna):
    """What a creature is kept under. The same DNA always has the same key, so nothing is kept twice."""
    return hashlib.sha256(json.dumps([float(v) for v in dna]).encode()).hexdigest()[:12]


def _path(key):
    if not KEY.fullmatch(key):
        raise ValueError('there is no such creature in the zoo')
    return FOLDER / f'{key}.json'


def _write(key, record):
    FOLDER.mkdir(exist_ok=True)
    path = _path(key)
    partial = path.with_suffix('.partial')
    partial.write_text(json.dumps({'format': FORMAT, **record}), encoding='utf-8')
    os.replace(partial, path)   # so a crash can't leave half a creature behind


def has(dna):
    return _path(key_of(dna)).exists()


def keep(dna, species, origin):
    """Keep a creature, unless it is there already, and return its key. `origin` says in words where it is from."""
    dna = _checked(dna)
    key = key_of(dna)
    if not _path(key).exists():
        _write(key, {'name': species, 'species': species, 'origin': origin, 'kept': time.time(), 'dna': dna})
    return key


def read(key):
    """{'key', 'name', 'species', 'origin', 'kept', 'dna'} of one creature. Starters have no 'kept'."""
    if key in STARTERS:
        name, about, dna = STARTERS[key]
        return {'key': key, 'name': name, 'species': '', 'origin': about, 'kept': None, 'dna': list(dna)}
    try:
        record = json.loads(_path(key).read_text(encoding='utf-8'))
        dna = _checked(record['dna']) if 'format' in record and record['format'] == FORMAT else modern(_checked(record['dna'], OLD_SIZE))
        return {'key': key, **{part: str(record[part]) for part in ('name', 'species', 'origin')},
                'kept': float(record['kept']), 'dna': dna}
    except FileNotFoundError:
        raise ValueError('there is no such creature in the zoo') from None
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise ValueError('that creature can’t be read') from error


def kept():
    """Every creature kept by hand, newest first. Any that can't be read are left out."""
    found = []
    for path in FOLDER.glob('*.json'):
        try:
            found.append(read(path.stem))
        except ValueError:
            continue
    return sorted(found, key=lambda record: (-record['kept'], record['key']))


def rename(key, name):
    """Give a creature a name of its own, or its species' name again if that is empty."""
    record = read(key)
    path = _path(key)       # which turns starters away
    name = ' '.join(name.split())
    if len(name) > LONGEST:
        raise ValueError(f'a name can have at most {LONGEST} letters')
    del record['key']
    _write(path.stem, {**record, 'name': name or record['species']})


def remove(key):
    _path(key).unlink(missing_ok=True)
