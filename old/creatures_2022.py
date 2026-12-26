
import math

class Creature:
    def __init__(self, name, x, y, vitals=None):
        self.x = x
        self.y = y
        self.facing = 0
        self.name = name
        if vitals is None:
            self.vitals = {
                'speed': 1,
                'health': 1,
                'armor': 1,
                'size': 1,
                'attack': 1,
                'vision_angle': 180,
                'vision_range': 10,
                'base_energy': 10,
                'replication_cost': .5
            }
        else:
            self.vitals = vitals
        self.energy = self.vitals['base_energy']

    def get_pos(self):
        return self.x, self.y, self.facing
        
    def move(self, vector, distance, facing=True):
        # returns new position based on angle in degrees and a distance
        # adjust for facing
        if facing:
            adj_angle = vector + self.facing    
        else:
            adj_angle = vector
        # correct for over 360s
        if adj_angle >= 360:
                adj_angle = adj_angle - 360
        elif adj_angle < 0:
            adj_angle = 360 - abs(adj_angle)
            
        quadrant = math.floor(adj_angle / 90)
        reduced_angle = adj_angle - quadrant * 90
        # no moving more than speed
        if abs(distance) > self.vitals['speed']:
            if distance < 0:
                distance = -self.vitals['speed']
            else:
                distance = self.vitals['speed']
        y = math.sin(reduced_angle * (math.pi / 180)) * distance
        x = math.cos(reduced_angle * (math.pi / 180)) * distance
        if quadrant == 1:
            tmp = x
            x = -y
            y = tmp
        elif quadrant == 2:
            x = -x
            y = -y
        elif quadrant == 3:
            tmp = x
            x = y
            y = -tmp
        # write new postiion
        self.x = self.x + x
        self.y = self.y + y
        self.facing = adj_angle
        # burn energy
        self.energy = self.energy - (abs(distance) * self.vitals['armor'] * self.vitals['size'] * self.vitals['attack'])

    


class Herbivore(Creature):
    def __init__(self, name, x=0, y=0):
        Creature.__init__(self, name, x, y)
    

    

if __name__ == "__main__":
    c = Herbivore(name='test')
    c.vitals['speed'] = 2
    print(c.get_pos(), c.energy)
    c.move(15, 1)
    print(c.get_pos(), c.energy)
    c.move(95, 2)
    print(c.get_pos(), c.energy)
    c.move(300, -2)
    print(c.get_pos(), c.energy)



# food is a creature that can't move and has low armor, stats, etc. herbivores attack food. higher attack gets through food's 'health' faster