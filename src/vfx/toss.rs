//! Drops pop out of whoever carried them: a short arc, one bounce, and still.

use bevy::prelude::*;
use bevy::sprite::Anchor;

/// Seconds of the arc and of the bounce after it, and how high they go.
const ARC: (f32, f32) = (0.34, 20.0);
const HOP: (f32, f32) = (0.16, 4.0);

/// Shows a drop flying to where it already lies. Only its picture moves; it is ready to be picked
/// up once this is gone.
#[derive(Component, Clone, Debug)]
pub struct Toss {
    /// Where it comes from, seen from where it lies.
    from: Vec2,
    /// The size of its picture.
    picture: Vec2,
    age: f32,
}

impl Toss {
    pub fn new(from: Vec2, picture: Vec2) -> Self {
        Self {
            from,
            picture,
            age: 0.0,
        }
    }

    /// Where the picture is, seen from where the drop lies; `None` once it lies still.
    fn offset(&self) -> Option<Vec2> {
        let arch = |share: f32, height: f32| height * 4.0 * share * (1.0 - share);
        let offset = if self.age < ARC.0 {
            let share = self.age / ARC.0;
            self.from * (1.0 - share) + Vec2::new(0.0, arch(share, ARC.1))
        } else if self.age < ARC.0 + HOP.0 {
            Vec2::new(0.0, arch((self.age - ARC.0) / HOP.0, HOP.1))
        } else {
            return None;
        };
        Some(offset.round())
    }
}

pub(super) fn toss_drops(
    time: Res<Time>,
    mut commands: Commands,
    mut drops: Query<(Entity, &mut Toss, &Transform, &mut Anchor)>,
) {
    for (entity, mut toss, transform, mut anchor) in &mut drops {
        toss.age += time.delta_secs();
        let Some(offset) = toss.offset() else {
            *anchor = Anchor::CENTER;
            commands.entity(entity).try_remove::<Toss>();
            continue;
        };
        // The anchor is the point of the picture that sits on the drop, before it is turned.
        let turned_back = (transform.rotation.inverse() * offset.extend(0.0)).xy();
        *anchor = Anchor(-turned_back / toss.picture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toss_starts_at_its_owner_and_ends_where_the_drop_lies() {
        let mut toss = Toss::new(Vec2::new(-30.0, 10.0), Vec2::splat(10.0));
        assert_eq!(toss.offset(), Some(toss.from), "at the owner");
        toss.age = ARC.0;
        assert_eq!(toss.offset(), Some(Vec2::ZERO), "on the ground");
        toss.age = ARC.0 + HOP.0 / 2.0;
        assert_eq!(toss.offset(), Some(Vec2::new(0.0, HOP.1)), "a last hop");
        toss.age = ARC.0 + HOP.0;
        assert_eq!(toss.offset(), None, "lies still");
    }
}
