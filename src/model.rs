//! Reuse the installed game's material sprites. All geometry is in sixteenths.
use mod_api::{BlockEntityDrawContext, CubeFace, EntityRenderState, EntityRenderer};
pub struct Porter;
fn part(d: &mut dyn BlockEntityDrawContext, a: [f32; 3], b: [f32; 3], s: &str, t: u32) -> bool {
    // A missing sprite skips all six identical faces. Keep the shape and tint
    // using Horizon's built-in white sprite even with an incomplete atlas.
    let faces = |sprite| [Some(CubeFace::new(sprite).with_uv([0., 0., 16., 16.])); 6];
    d.cube(a, b, faces(s), t) || d.cube(a, b, faces("horizon/white"), t)
}
// CubeFace looks up atlas keys directly. Vanilla keys omit the minecraft: prefix.
const OAK: &str = "block/oak_planks";
const METAL: &str = "block/iron_block";
const GOLD: &str = "block/gold_block";
const DARK: u32 = 0x433035;
fn stride(phase: f32, speed: f32, side: f32, i: i32) -> f32 {
    (phase * 0.88 + i as f32 * 2.35).sin() * speed.clamp(0., 1.) * 39. * side
}
impl EntityRenderer for Porter {
    fn submit(
        &self,
        e: &EntityRenderState,
        d: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let m = e.living.ok_or("Expected living porter")?;
        let v = m.walk_animation_speed.clamp(0., 1.);
        let mut ok = true;
        d.push();
        d.rotate_about([0., 1., 0.], -m.body_rot, [0.; 3]);
        for side in [-1., 1.] {
            let x = side * 4.6;
            for i in -1..=1 {
                let z = i as f32 * 3.2;
                d.push();
                d.rotate_about(
                    [1., 0., 0.],
                    stride(m.walk_animation_pos, v, side, i),
                    [x / 16., 0.25, z / 16.],
                );
                ok &= part(
                    d,
                    [x - 0.7, 0.8, z - 0.6],
                    [x + 0.7, 4.7, z + 0.6],
                    GOLD,
                    0xf7a761,
                );
                ok &= part(d, [x - 1., 0., z - 1.], [x + 1., 1.4, z + 1.4], METAL, DARK);
                d.pop();
            }
        }
        let lift = 0.024 * v * (m.walk_animation_pos * 1.76).sin().abs();
        BlockEntityDrawContext::translate(d, [0., lift, 0.]);
        ok &= part(d, [-7., 3.7, -5.], [7., 9.2, 5.], OAK, 0xe89b62);
        ok &= part(d, [-7.1, 3.55, -5.1], [7.1, 4.4, 5.1], METAL, DARK);
        ok &= part(d, [-7.1, 8.85, -5.1], [7.1, 9.3, 5.1], METAL, DARK);
        for side in [-1., 1.] {
            let x = 5. * side;
            ok &= part(
                d,
                [x - 0.8, 4.2, -5.15],
                [x + 0.8, 8.97, 5.15],
                METAL,
                0x446268,
            );
            let a = 7.6 * side;
            for z in [-2., 2.] {
                ok &= part(
                    d,
                    [a - 0.7, 6., z - 0.4],
                    [a + 0.7, 7., z + 0.4],
                    GOLD,
                    0xffdb9c,
                );
            }
            let b = 8.35 * side;
            ok &= part(d, [b - 0.4, 6., -2.4], [b + 0.4, 7., 2.4], GOLD, 0xffdb9c);
        }
        d.push();
        d.rotate_about(
            [1., 0., 0.],
            -2.5 * (1. + (e.age * 0.118).sin()),
            [0., 9.3 / 16., -5. / 16.],
        );
        ok &= part(d, [-7., 9.3, -5.], [7., 12., 5.], OAK, 0xffc478);
        for side in [-1., 1.] {
            let x = 5. * side;
            ok &= part(
                d,
                [x - 0.8, 9.3, -5.15],
                [x + 0.8, 12.2, 5.15],
                METAL,
                0x446268,
            );
            ok &= part(
                d,
                [x - 0.3, 10., 5.16],
                [x + 0.3, 10.6, 5.35],
                GOLD,
                0xffffff,
            );
        }
        ok &= part(d, [-1.2, 7.6, 5.18], [1.2, 10.6, 5.8], GOLD, 0xffcd86);
        ok &= part(d, [-0.4, 8.2, 5.81], [0.4, 9.4, 5.92], METAL, DARK);
        d.pop();
        d.pop();
        if ok {
            Ok(())
        } else {
            Err("Missing porter material".into())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sprites {
        missing: bool,
        drawn: Vec<String>,
    }
    impl BlockEntityDrawContext for Sprites {
        fn cube(
            &mut self,
            _: [f32; 3],
            _: [f32; 3],
            faces: [Option<CubeFace<'_>>; 6],
            _: u32,
        ) -> bool {
            let sprite = faces[0].unwrap().sprite;
            assert!(faces.into_iter().all(|face| face.unwrap().sprite == sprite));
            if self.missing && sprite != "horizon/white" {
                return false;
            }
            self.drawn.push(sprite.to_owned());
            true
        }
    }

    #[test]
    fn porter_uses_atlas_keys_and_recovers_missing_sprites() {
        let mut atlas = Sprites::default();
        for missing in [false, true] {
            atlas.missing = missing;
            for sprite in [OAK, METAL, GOLD] {
                assert!(part(&mut atlas, [0.; 3], [1.; 3], sprite, 0xffffff));
            }
        }
        assert_eq!(
            atlas.drawn,
            [
                "block/oak_planks",
                "block/iron_block",
                "block/gold_block",
                "horizon/white",
                "horizon/white",
                "horizon/white"
            ]
        );
    }

    #[test]
    fn feet_alternate() {
        for i in -1..=1 {
            assert_eq!(super::stride(1., 0., 1., i), 0.);
            assert_eq!(super::stride(1., 1., 1., i), -super::stride(1., 1., -1., i));
        }
    }
}
