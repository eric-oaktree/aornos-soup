"""What a world is like when it begins. The same settings, seed included, always give the same world."""
import random
from dataclasses import asdict, dataclass, fields

from terrain import HEIGHT, WIDTH

MAX_SEED = 2 ** 53 - 1      # the largest whole number a web page can hold exactly
STARTS = ('origins', 'blank', 'classic')     # the first cells, nothing at all, or ready-made life
SIZES = {'small': (1000, 700), 'medium': (WIDTH, HEIGHT), 'large': (2000, 1400)}    # half and twice the area of medium
LENGTHS = (600, 3000, 50)       # least and most a side can be, and the step between
YES, NO = ('1', 'true', 'yes', 'on'), ('0', 'false', 'no', 'off')

# setting: (least, most, step, label, what it does)
RANGES = {
    'water': (0.3, 0.95, 0.05, 'Water', 'Share of the world under the sea.'),
    'tide': (0.0, 0.1, 0.01, 'Tides', 'How much more or less is under water at high and low tide.'),
    'vents': (1, 20, 1, 'Broth vents', 'Places where food wells up in a medium world. Bigger ones have more.'),
    'blooms': (0, 20, 1, 'Poison blooms', 'Toxic patches that drift over land and sea in a medium world. They hurt animals, but can be seen and smelled.'),
    'light': (0.5, 2.0, 0.1, 'Light', 'Compared with usual. More feeds more plants, and all that eats them.'),
    'seasons': (0.0, 0.9, 0.1, 'Seasons', 'How much brighter summer is than average, and winter darker.'),
    'nights': (0.0, 1.0, 0.1, 'Nights', 'How dark they get. At 0 it is always day.'),
    'mutation': (0.25, 3.0, 0.25, 'Mutation', 'How often children differ from their parents. Lines still evolve rates of their own.'),
}


@dataclass(frozen=True)
class Settings:
    seed: int
    start: str = 'origins'
    water: float = 0.8
    tide: float = 0.04
    vents: int = 8
    blooms: int = 6
    light: float = 1.0
    seasons: float = 0.4
    nights: float = 1.0
    mutation: float = 1.5
    width: int = WIDTH
    height: int = HEIGHT
    wrap: bool = True       # whether what leaves by one edge comes back in by the other

    @classmethod
    def make(cls, values=None):
        """Settings from {name: number or text}. What is left out is as usual, and a missing seed is picked
        at random. Raises ValueError for anything that makes no sense."""
        values = {name: value for name, value in (values or {}).items() if value not in ('', None)}
        unknown = set(values) - {field.name for field in fields(cls)}
        if unknown:
            raise ValueError(f'unknown settings: {", ".join(sorted(unknown))}')
        start = values.pop('start', 'origins')
        if start not in STARTS:
            raise ValueError(f'a world starts from {", ".join(STARTS[:-1])} or {STARTS[-1]}')
        wrap = str(values.pop('wrap', True)).lower()
        if wrap not in YES + NO:
            raise ValueError('wrap has to be true or false')
        try:
            seed = int(values.pop('seed', random.randrange(1, 10 ** 6)))
            sides = {name: float(values.pop(name)) for name in ('width', 'height') if name in values}
            numbers = {name: int(value) if name in ('vents', 'blooms') else float(value) for name, value in values.items()}
        except (TypeError, ValueError, OverflowError):
            raise ValueError('settings have to be numbers, and the seed a whole one') from None
        if not 0 <= seed <= MAX_SEED:
            raise ValueError(f'the seed has to be from 0 to {MAX_SEED}')
        least, most, step = LENGTHS
        for name, value in sides.items():
            if not least <= value <= most or value % step:
                raise ValueError(f'the {name} has to be from {least} to {most}, in steps of {step}')
            sides[name] = int(value)
        for name, value in numbers.items():
            least, most, _, label, _ = RANGES[name]
            if not least <= value <= most:     # also turns away "not a number"
                raise ValueError(f'{label} has to be from {least} to {most}')
        return cls(seed=seed, start=start, wrap=wrap in YES, **sides, **numbers)

    def as_dict(self):
        return asdict(self)


def form():
    """The settings a person can choose, for the page to show."""
    usual = Settings(seed=0)
    return [{'name': name, 'least': least, 'most': most, 'step': step, 'label': label, 'about': about, 'usual': getattr(usual, name)}
            for name, (least, most, step, label, about) in RANGES.items()]
