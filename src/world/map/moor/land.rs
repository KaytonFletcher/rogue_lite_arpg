//! The shape of a moor: the course, its clearings, the road, the river and the forest's edge.

use std::f32::consts::PI;

use bevy::prelude::*;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

/// Column where the ferry lands.
pub(super) const LANDING: f32 = 9.0;
/// Columns between the gate and the east edge.
const GATE_INSET: f32 = 9.0;
/// Rows from the course up to the palisade.
const GATE_RISE: f32 = 5.6;

/// 0 below 0, 1 above 1, and an S-curve between.
pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth noise in 0..1 with one bump per unit.
pub(super) struct Noise {
    values: Vec<f32>,
}

impl Noise {
    const SIDE: i32 = 64;

    fn roll(random_generator: &mut ChaCha8Rng) -> Self {
        Self {
            values: (0..Self::SIDE * Self::SIDE)
                .map(|_| random_generator.random_range(0.0..1.0))
                .collect(),
        }
    }

    pub(super) fn at(&self, x: f32, y: f32) -> f32 {
        let value = |column: f32, row: f32| {
            let column = (column as i32).rem_euclid(Self::SIDE);
            let row = (row as i32).rem_euclid(Self::SIDE);
            self.values[(row * Self::SIDE + column) as usize]
        };
        let (left, bottom) = (x.floor(), y.floor());
        let (across, up) = (ease(x - left), ease(y - bottom));
        let low = value(left, bottom).lerp(value(left + 1.0, bottom), across);
        let high = value(left, bottom + 1.0).lerp(value(left + 1.0, bottom + 1.0), across);
        low.lerp(high, up)
    }
}

/// A wide stretch of open ground, meant for a fight.
pub(super) struct Clearing {
    pub(super) center: Vec2,
    /// Half its length along the course.
    reach: f32,
    /// Open ground above and below the center.
    above: f32,
    below: f32,
}

/// The curves that everything else is measured against.
pub(super) struct Land {
    pub(super) size: Vec2,
    pub(super) clearings: Vec<Clearing>,
    /// Corner points of the course, west to east.
    course: Vec<Vec2>,
    /// Points along the road's middle, a quarter tile apart.
    pub(super) road: Vec<Vec2>,
    pub(super) noise: Noise,
}

impl Land {
    /// Half the open height of a neck, above and below the course.
    const NECK_ABOVE: f32 = 3.1;
    const NECK_BELOW: f32 = 2.9;
    const RIVER_WIDTH: f32 = 6.6;

    pub(super) fn roll(
        size: Vec2,
        clearings: u32,
        spacing: f32,
        random_generator: &mut ChaCha8Rng,
    ) -> Self {
        let noise = Noise::roll(random_generator);
        let mut random = |low: f32, high: f32| random_generator.random_range(low..high);
        // Clearings lie by turns north and south of the middle, so the road winds.
        let mut northward = if random(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        let clearings: Vec<_> = (0..clearings)
            .map(|index| {
                northward = -northward;
                Clearing {
                    center: Vec2::new(
                        19.0 + spacing * index as f32 + random(-2.0, 2.0),
                        22.0 + northward * random(1.0, 3.2),
                    ),
                    reach: random(9.6, 10.8),
                    above: random(6.8, 7.8),
                    below: random(6.0, 6.8),
                }
            })
            .collect();
        let first = clearings[0].center.y - 3.0;
        let last = clearings[clearings.len() - 1].center.y;
        let mut course = vec![Vec2::new(4.0, first)];
        course.extend(clearings.iter().map(|clearing| clearing.center));
        course.push(Vec2::new(size.x - GATE_INSET, last + random(-1.0, 1.0)));
        course.push(Vec2::new(size.x, last));
        let phase = random(0.0, 2.0 * PI);

        let mut land = Self {
            size,
            clearings,
            course,
            road: Vec::new(),
            noise,
        };
        land.lay_road(phase);
        land
    }

    /// The road leaves the landing, winds along the course and turns north through the gate.
    fn lay_road(&mut self, phase: f32) {
        let bank = self.bank(LANDING) + 0.3;
        let gate = self.gate_foot();
        let mut x = LANDING;
        while x <= gate.x {
            let wind = 1.5 * (x / 6.3 + phase).sin() * (1.0 - 0.4 * self.openness(x));
            let onto_course = ease((x - LANDING) / 6.0);
            let y = bank.lerp(self.course_at(x) - 0.6 + wind, onto_course);
            self.road.push(Vec2::new(x, y));
            x += 0.25;
        }
        let mut y = self.road.last().map_or(gate.y, |end| end.y);
        while y < gate.y + 4.0 {
            self.road.push(Vec2::new(gate.x, y));
            y += 0.25;
        }
    }

    /// Height of the course at `x`.
    pub(super) fn course_at(&self, x: f32) -> f32 {
        self.course.windows(2).find(|ends| x <= ends[1].x).map_or(
            self.course[self.course.len() - 1].y,
            |ends| {
                let across = (x - ends[0].x) / (ends[1].x - ends[0].x);
                ends[0].y.lerp(ends[1].y, ease(across))
            },
        )
    }

    /// Where the middle of the gate touches the ground.
    pub(super) fn gate_foot(&self) -> Vec2 {
        let x = (self.size.x - GATE_INSET).floor() + 0.5;
        Vec2::new(x, self.course_at(x) + GATE_RISE)
    }

    fn nearest_clearing(&self, x: f32) -> &Clearing {
        self.clearings
            .iter()
            .min_by(|a, b| (a.center.x - x).abs().total_cmp(&(b.center.x - x).abs()))
            .unwrap_or(&self.clearings[0])
    }

    /// How wide the open ground is at `x`: 0 in a neck, 1 in a clearing.
    fn openness(&self, x: f32) -> f32 {
        let clearing = self.nearest_clearing(x);
        ease((clearing.reach - (clearing.center.x - x).abs()) / 4.5)
    }

    /// Where open ground meets the forest.
    pub(super) fn forest_edge(&self, x: f32) -> f32 {
        let above = Self::NECK_ABOVE.lerp(self.nearest_clearing(x).above, self.openness(x));
        let edge = self.course_at(x) + above + (self.noise.at(x / 4.3, 1.5) - 0.5) * 2.6;
        let gate = self.gate_foot();
        if (x - gate.x).abs() < 3.4 {
            edge.max(gate.y + 4.9)
        } else {
            edge
        }
    }

    /// The river's near bank.
    pub(super) fn bank(&self, x: f32) -> f32 {
        let below = Self::NECK_BELOW.lerp(self.nearest_clearing(x).below, self.openness(x));
        self.course_at(x) - below + (self.noise.at(x / 3.7, 9.5) - 0.5) * 2.0
    }

    /// The river's far bank.
    pub(super) fn far_bank(&self, x: f32) -> f32 {
        self.bank(x) - Self::RIVER_WIDTH + (self.noise.at(x / 5.1, 20.5) - 0.5) * 2.4
    }

    pub(super) fn west_edge(&self, y: f32) -> f32 {
        3.2 + self.noise.at(3.3, y / 3.1) * 2.2
    }

    pub(super) fn east_edge(&self, y: f32) -> f32 {
        self.size.x - 4.4 - self.noise.at(7.7, y / 2.9) * 1.6
    }

    pub(super) fn in_forest(&self, at: Vec2) -> bool {
        at.y > self.bank(at.x)
            && (at.y > self.forest_edge(at.x)
                || at.x < self.west_edge(at.y)
                || at.x > self.east_edge(at.y))
    }

    /// How far ash covers the ground: none in the west, a broken fringe, then all of it.
    pub(super) fn ash_at(&self, at: Vec2) -> f32 {
        let eastward = (at.x / self.size.x - 0.42) / 0.2;
        ease(eastward + (self.noise.at(at.x / 5.0 + 23.0, at.y / 5.0 + 40.0) - 0.5) * 0.7)
    }

    pub(super) fn road_distance(&self, at: Vec2) -> f32 {
        self.road
            .iter()
            .map(|point| point.distance_squared(at))
            .fold(f32::INFINITY, f32::min)
            .sqrt()
    }
}
