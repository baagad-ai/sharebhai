use std::rc::Rc;

use sharebhai_glass::{Glass, GlassError, Scene, ShellShape};

use super::anim::{Damage, damage};
use super::present::Dib;

const KEEP: usize = 4;
const FRAMES: usize = 3;

struct Slot {
    dib: Dib,
    size: (u32, u32),
    painted: Option<Rc<Scene>>,
    frames: Vec<(Rc<Scene>, Vec<u32>)>,
    used: u64,
}

fn cacheable(scene: &Scene) -> bool {
    !scene
        .ops
        .iter()
        .any(|op| matches!(op, sharebhai_glass::DrawOp::Thumb { .. }))
}

#[derive(Default)]
pub struct Canvas {
    slots: Vec<Slot>,
    clock: u64,
}

pub struct Painted<'a> {
    pub pixels: &'a [u32],
    pub width: usize,
    pub height: usize,
    pub repainted: bool,
}

impl Canvas {
    pub fn paint(
        &mut self,
        glass: &mut Glass,
        scene: &Rc<Scene>,
        shape: Option<ShellShape>,
    ) -> Result<Painted<'_>, GlassError> {
        let size = scene.device_size();
        self.clock += 1;
        let at = match self.slots.iter().position(|s| s.size == size) {
            Some(at) => at,
            None => {
                let dib = Dib::new(size.0 as i32, size.1 as i32)
                    .map_err(|e| GlassError::Device(e.to_string()))?;
                if self.slots.len() >= KEEP
                    && let Some(old) = (0..self.slots.len()).min_by_key(|i| self.slots[*i].used)
                {
                    self.slots.swap_remove(old);
                }
                self.slots.push(Slot {
                    dib,
                    size,
                    painted: None,
                    frames: Vec::new(),
                    used: 0,
                });
                self.slots.len() - 1
            }
        };
        let slot = &mut self.slots[at];
        slot.used = self.clock;
        let old = slot.painted.take();
        let region = match (&shape, &old) {
            (None, Some(old)) => damage(old, scene),
            _ => Damage::Full,
        };
        let remembered = shape
            .is_none()
            .then(|| slot.frames.iter().position(|(s, _)| **s == **scene))
            .flatten();
        if region == Damage::Same {
            slot.painted = old;
        } else if let Some(at) = remembered {
            slot.dib.pixels().copy_from_slice(&slot.frames[at].1);
            slot.painted = Some(scene.clone());
        } else {
            let rect = match region {
                Damage::Region(r) => Some(r),
                _ => None,
            };
            let target = slot.dib.target();
            // SAFETY: the target is this slot's own DIB section and DC, alive for the call, sized to the scene.
            unsafe { glass.paint_to_target(scene, shape, &target, rect)? };
            slot.painted = shape.is_none().then(|| scene.clone());
            if shape.is_none() && cacheable(scene) {
                if slot.frames.len() >= FRAMES {
                    slot.frames.remove(0);
                }
                let pixels = slot.dib.pixels_ref().to_vec();
                slot.frames.push((scene.clone(), pixels));
            }
        }
        Ok(Painted {
            pixels: slot.dib.pixels_ref(),
            width: size.0 as usize,
            height: size.1 as usize,
            repainted: region != Damage::Same,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::test_core;
    use super::super::view::{Ambient, capsule_input};
    use super::*;
    use phone_share::island::capsule::capsule_view;
    use sharebhai_glass::{Appearance, Surface};

    fn rest(glass: &mut Glass, blink: bool) -> Rc<Scene> {
        let facts = test_core("canvas").island_facts();
        let ambient = Ambient { blink };
        let view = capsule_view(&capsule_input(&facts, Appearance::default(), &ambient));
        Rc::new(glass.layout(&Surface::Rest(view), 1.5))
    }

    fn pixels(c: &mut Canvas, g: &mut Glass, s: &Rc<Scene>, shape: Option<ShellShape>) -> Vec<u32> {
        c.paint(g, s, shape).expect("paint").pixels.to_vec()
    }

    #[test]
    fn a_damage_repaint_matches_a_full_repaint() {
        let mut glass = Glass::new(Appearance::default()).expect("glass");
        let calm = rest(&mut glass, false);
        let mut blink = (*calm).clone();
        for op in &mut blink.ops {
            if let sharebhai_glass::DrawOp::Bhai { state, .. } = op {
                *state = sharebhai_island_model::BhaiState::Rest;
            }
        }
        let blink = Rc::new(blink);
        assert_ne!(calm.ops, blink.ops);
        assert!(matches!(
            super::super::anim::damage(&calm, &blink),
            Damage::Region(_)
        ));
        let mut local = Canvas::default();
        pixels(&mut local, &mut glass, &calm, None);
        let partial = pixels(&mut local, &mut glass, &blink, None);
        let mut fresh = Canvas::default();
        let full = pixels(&mut fresh, &mut glass, &blink, None);
        assert_eq!(partial, full);
        let back = pixels(&mut local, &mut glass, &calm, None);
        let mut other = Canvas::default();
        assert_eq!(back, pixels(&mut other, &mut glass, &calm, None));
    }

    #[test]
    fn alternating_scenes_reproduce_their_pixels_from_the_frame_cache() {
        let mut glass = Glass::new(Appearance::default()).expect("glass");
        let calm = rest(&mut glass, false);
        let mut other = (*calm).clone();
        for op in &mut other.ops {
            if let sharebhai_glass::DrawOp::Bhai { state, .. } = op {
                *state = sharebhai_island_model::BhaiState::Rest;
            }
        }
        let other = Rc::new(other);
        let mut fresh = Canvas::default();
        let want_calm = pixels(&mut fresh, &mut glass, &calm, None);
        let mut fresh = Canvas::default();
        let want_other = pixels(&mut fresh, &mut glass, &other, None);
        assert_ne!(want_calm, want_other);
        let mut canvas = Canvas::default();
        for _ in 0..3 {
            assert_eq!(pixels(&mut canvas, &mut glass, &calm, None), want_calm);
            assert_eq!(pixels(&mut canvas, &mut glass, &other, None), want_other);
        }
        let small = ShellShape {
            width: 100.0,
            height: 30.0,
            radius: 10.0,
        };
        pixels(&mut canvas, &mut glass, &calm, Some(small));
        assert_eq!(pixels(&mut canvas, &mut glass, &other, None), want_other);
    }

    #[test]
    fn an_unchanged_scene_leaves_the_pixels_alone() {
        let mut glass = Glass::new(Appearance::default()).expect("glass");
        let scene = rest(&mut glass, false);
        let mut canvas = Canvas::default();
        let first = pixels(&mut canvas, &mut glass, &scene, None);
        assert_eq!(first, pixels(&mut canvas, &mut glass, &scene, None));
    }

    #[test]
    fn a_morph_frame_is_not_reused_as_the_settled_scene() {
        let mut glass = Glass::new(Appearance::default()).expect("glass");
        let scene = rest(&mut glass, false);
        let small = ShellShape {
            width: scene.shell.width() * 0.6,
            height: scene.shell.height(),
            radius: 12.0,
        };
        let mut canvas = Canvas::default();
        let settled = pixels(&mut canvas, &mut glass, &scene, None);
        let morphing = pixels(&mut canvas, &mut glass, &scene, Some(small));
        assert_ne!(settled, morphing);
        let after = pixels(&mut canvas, &mut glass, &scene, None);
        assert_eq!(settled, after);
    }

    #[test]
    fn a_new_size_gets_its_own_buffer_and_the_old_one_stays_valid() {
        let mut glass = Glass::new(Appearance::default()).expect("glass");
        let scene = rest(&mut glass, false);
        let facts = test_core("canvas-wide").island_facts();
        let wide = Rc::new(glass.layout(
            &Surface::Drop(phone_share::island::targets::drop_view(
                &facts.devices_input(),
                None,
                None,
                &phone_share::island::targets::Look {
                    show_bhai: true,
                    energy: facts.bhai_energy,
                    reduced_motion: false,
                },
            )),
            1.5,
        ));
        assert_ne!(scene.device_size(), wide.device_size());
        let mut canvas = Canvas::default();
        let a = pixels(&mut canvas, &mut glass, &scene, None);
        pixels(&mut canvas, &mut glass, &wide, None);
        assert_eq!(a, pixels(&mut canvas, &mut glass, &scene, None));
    }
}
