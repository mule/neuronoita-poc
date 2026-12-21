use crate::Game;

impl Game {
    /// Continue sim's FNV-1a. Integers are little endian, pairs x then y,
    /// flags and enum tags one byte. Hash previous buttons, character count
    /// (u8), characters in ID order, then all bolt and flying slots in index
    /// order. Each slot starts with 0 for vacant or 1 and its fields for
    /// occupied. Fields follow declaration order, Cell uses Epic 1 order.
    pub fn digest(&self) -> u64 {
        let mut hash = sim::digest(&self.world);
        if self.characters.is_empty() {
            return hash;
        }
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        };
        macro_rules! fields {
            ($($v:expr),+ $(,)?)=>{ $(feed(&($v).to_le_bytes());)+ };
        }
        fields!(self.previous_held, self.characters.len() as u8);
        for c in &self.characters {
            let l = c.loadout;
            let m = c.movement;
            let s = c.swing;
            fields!(
                c.position.0,
                c.position.1,
                c.velocity.0,
                c.velocity.1,
                c.spawn.0,
                c.spawn.1,
                c.facing_right as u8,
                c.health,
                c.pending_damage,
                c.ticks_since_damage,
                c.respawn_ticks,
                c.energy,
                l.ranged,
                l.melee,
                l.outfit,
                l.armour,
                m.grounded as u8,
                m.submerged as u8,
                m.jet as u8,
                m.jump_held,
                m.late_jump,
                m.early_jump,
                m.landing_speed,
                s.action as u8,
                s.age,
                s.aim.0,
                s.aim.1,
                s.hits,
                s.lifted,
                s.cut,
                s.wall_kicked as u8,
                c.gun_cooldown,
                c.input.held,
                c.input.aim.0,
                c.input.aim.1,
                c.pressed
            );
        }
        for slot in &self.bolts {
            fields!(slot.is_some() as u8);
            if let Some(b) = slot {
                fields!(
                    b.owner,
                    b.gun,
                    b.position.0,
                    b.position.1,
                    b.velocity.0,
                    b.velocity.1,
                    b.remaining,
                    b.fired_at,
                    b.hits
                );
            }
        }
        for slot in &self.flying {
            fields!(slot.is_some() as u8);
            if let Some(f) = slot {
                let c = f.cell;
                fields!(
                    f.owner,
                    c.material as u8,
                    c.temperature,
                    c.life,
                    c.flags,
                    c.variation,
                    c.vx,
                    c.vy,
                    f.position.0,
                    f.position.1,
                    f.velocity.0,
                    f.velocity.1,
                    f.landing.0,
                    f.landing.1,
                    f.stopped as u8
                );
            }
        }
        hash
    }
}
