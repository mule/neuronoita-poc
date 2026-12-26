use crate::{Bolt, Character, Flying, Game, Input, Loadout, Movement, Swing, guard};
use sim::Cell;

/// Feed whole numbers to a digest, little endian.
macro_rules! feed {
    ($to:expr; $($v:expr),+ $(,)?) => { $(($to)(&($v).to_le_bytes());)+ };
}
pub(crate) use feed;

impl Game {
    /// Continue sim's FNV-1a. Integers are little endian, pairs x then y,
    /// flags and enum tags one byte. Hash previous buttons, character count
    /// (u8), characters in ID order, then all bolt and flying slots in index
    /// order. Each slot starts with 0 for vacant or 1 and its fields for
    /// occupied. Fields follow declaration order, Cell uses Epic 1 order. A
    /// flying slot ends with stopped, then the handled bits (u8). Last come
    /// the light, the guards and a door, whose modules list their own fields. Lists
    /// start with their length (u16).
    pub fn digest(&self) -> u64 {
        let Game {
            world,
            characters,
            previous_held,
            bolts,
            flying,
            light,
            guards,
            door,
        } = self;
        let mut hash = sim::digest(world);
        if characters.is_empty() {
            return hash;
        }
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        };
        macro_rules! fields {
            ($($v:expr),+ $(,)?) => { feed!(feed; $($v),+) };
        }
        fields!(previous_held, characters.len() as u8);
        for &c in characters {
            let Character {
                position,
                velocity,
                spawn,
                facing_right,
                health,
                pending_damage,
                ticks_since_damage,
                respawn_ticks,
                energy,
                loadout,
                hand,
                swap_ticks,
                early,
                early_ticks,
                torch,
                movement,
                swing,
                gun_cooldown,
                input,
                pressed,
            } = c;
            fields!(
                position.0,
                position.1,
                velocity.0,
                velocity.1,
                spawn.0,
                spawn.1,
                facing_right as u8,
                health,
                pending_damage,
                ticks_since_damage,
                respawn_ticks,
                energy
            );

            let Loadout {
                ranged,
                melee,
                outfit,
                armour,
            } = loadout;
            fields!(ranged, melee, outfit, armour);
            fields!(hand as u8, swap_ticks, early, early_ticks, torch as u8);

            let Movement {
                grounded,
                submerged,
                jet,
                jump_held,
                late_jump,
                early_jump,
                landing_speed,
                low,
            } = movement;
            fields!(
                grounded as u8,
                submerged as u8,
                jet as u8,
                jump_held,
                late_jump,
                early_jump,
                landing_speed,
                low as u8
            );

            let Swing {
                action,
                age,
                aim,
                hits,
                lifted,
                cut,
                wall_kicked,
            } = swing;
            fields!(
                action as u8,
                age,
                aim.0,
                aim.1,
                hits,
                lifted,
                cut,
                wall_kicked as u8
            );

            let Input { held, aim } = input;
            fields!(gun_cooldown, held, aim.0, aim.1, pressed);
        }
        for &slot in bolts {
            fields!(slot.is_some() as u8);
            if let Some(Bolt {
                owner,
                gun,
                position,
                velocity,
                remaining,
                fired_at,
                hits,
            }) = slot
            {
                fields!(
                    owner, gun, position.0, position.1, velocity.0, velocity.1, remaining,
                    fired_at, hits
                );
            }
        }
        for &slot in flying {
            fields!(slot.is_some() as u8);
            if let Some(Flying {
                owner,
                cell,
                position,
                velocity,
                landing,
                stopped,
                handled,
            }) = slot
            {
                let Cell {
                    material,
                    temperature,
                    life,
                    flags,
                    variation,
                    vx,
                    vy,
                } = cell;
                fields!(
                    owner,
                    material as u8,
                    temperature,
                    life,
                    flags,
                    variation,
                    vx,
                    vy,
                    position.0,
                    position.1,
                    velocity.0,
                    velocity.1,
                    landing.0,
                    landing.1,
                    stopped as u8,
                    handled
                );
            }
        }
        light.digest(&mut feed);
        guard::digest(guards, &mut feed);
        // Only with a door, so other games keep their digest.
        if let Some((door, state)) = door {
            door.digest(state, &mut feed);
        }
        hash
    }
}
